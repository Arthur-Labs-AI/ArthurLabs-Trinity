//! Recorded-file recognition through Microsoft's in-process desktop SAPI engine.
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use windows::core::{w, IUnknown, Interface, PCWSTR, PWSTR};
use windows::Win32::Media::Speech::{
    ISpObjectToken, ISpObjectTokenCategory, ISpRecoContext, ISpRecoResult, ISpRecognizer,
    ISpStream, SpInprocRecognizer, SpObjectTokenCategory, SpStream, SPCAT_RECOGNIZERS,
    SPEI_END_SR_STREAM, SPEI_RECOGNITION, SPEI_RESERVED1, SPEI_RESERVED2, SPET_LPARAM_IS_OBJECT,
    SPEVENT, SPFM_OPEN_READONLY, SPLO_STATIC, SPRST_ACTIVE_ALWAYS, SPRS_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED,
};

use crate::async_util::BoxFuture;

use super::{selection::SpeechLanguage, system::SystemRecognizer, SttError, SystemStatus};

pub struct WindowsSystemSpeech;

impl SystemRecognizer for WindowsSystemSpeech {
    fn availability(&self, language: SpeechLanguage) -> BoxFuture<'_, SystemStatus> {
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let Ok(_apartment) = Apartment::new() else {
                    return SystemStatus::Unavailable;
                };
                match recognizer(language) {
                    Ok(_) => SystemStatus::Ready,
                    Err(SttError::System(status)) => status,
                    Err(_) => SystemStatus::Unavailable,
                }
            })
            .await
            .unwrap_or(SystemStatus::Unavailable)
        })
    }

    fn recognize<'a>(
        &'a self,
        path: &'a Path,
        _: &'a [u8],
        language: SpeechLanguage,
    ) -> BoxFuture<'a, Result<String, SttError>> {
        Box::pin(async move {
            let path = path.to_owned();
            tokio::task::spawn_blocking(move || recognize_file(&path, language))
                .await
                .map_err(|_| SttError::OnDeviceFailed)?
        })
    }
}

struct Apartment;

impl Apartment {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn recognizer(language: SpeechLanguage) -> Result<ISpRecognizer, SttError> {
    let unavailable = |_| SttError::System(SystemStatus::Unavailable);
    // Match only Microsoft desktop engines and the requested LCID. SAPI's
    // shared mic recognizer and Windows online dictation are not used.
    let filter = match language {
        SpeechLanguage::En => w!("Vendor=Microsoft;Language=409"),
        SpeechLanguage::Bg => w!("Vendor=Microsoft;Language=402"),
    };
    unsafe {
        let category: ISpObjectTokenCategory =
            CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_INPROC_SERVER)
                .map_err(unavailable)?;
        category
            .SetId(SPCAT_RECOGNIZERS, false)
            .map_err(unavailable)?;
        let tokens = category
            .EnumTokens(filter, PCWSTR::null())
            .map_err(unavailable)?;
        let mut token: Option<ISpObjectToken> = None;
        tokens.Next(1, &mut token, None).map_err(unavailable)?;
        let token = token.ok_or(SttError::System(match language {
            SpeechLanguage::En => SystemStatus::LanguageNotInstalled,
            SpeechLanguage::Bg => SystemStatus::UnsupportedLanguage,
        }))?;
        let recognizer: ISpRecognizer =
            CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_INPROC_SERVER)
                .map_err(unavailable)?;
        recognizer.SetRecognizer(&token).map_err(unavailable)?;
        Ok(recognizer)
    }
}

fn recognize_file(path: &Path, language: SpeechLanguage) -> Result<String, SttError> {
    let failed = |_| SttError::OnDeviceFailed;
    let _apartment = Apartment::new().map_err(failed)?;
    let recognizer = recognizer(language)?;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let stream: ISpStream =
            CoCreateInstance(&SpStream, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        stream
            .BindToFile(PCWSTR(wide.as_ptr()), SPFM_OPEN_READONLY, None, None, 0)
            .map_err(failed)?;
        recognizer.SetInput(&stream, true).map_err(failed)?;
        let context = recognizer.CreateRecoContext().map_err(failed)?;
        context.SetNotifyWin32Event().map_err(failed)?;
        let interest = (1u64 << SPEI_END_SR_STREAM.0) | (1u64 << SPEI_RECOGNITION.0);
        // SAPI also requires the two reserved bits in SPFEI.
        let interest = interest | (1u64 << SPEI_RESERVED1.0) | (1u64 << SPEI_RESERVED2.0);
        context.SetInterest(interest, interest).map_err(failed)?;
        let grammar = context.CreateGrammar(1).map_err(failed)?;
        grammar
            .LoadDictation(PCWSTR::null(), SPLO_STATIC)
            .map_err(failed)?;
        grammar.SetDictationState(SPRS_ACTIVE).map_err(failed)?;
        recognizer
            .SetRecoState(SPRST_ACTIVE_ALWAYS)
            .map_err(failed)?;
        transcript(&context)
    }
}

fn transcript(context: &ISpRecoContext) -> Result<String, SttError> {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut phrases = Vec::new();
    while Instant::now() < deadline {
        unsafe {
            context
                .WaitForNotifyEvent(250)
                .map_err(|_| SttError::OnDeviceFailed)?;
            loop {
                let mut event = SPEVENT::default();
                let mut fetched = 0;
                context
                    .GetEvents(1, &mut event, &mut fetched)
                    .map_err(|_| SttError::OnDeviceFailed)?;
                if fetched == 0 {
                    break;
                }
                // SPEVENT's first two 16-bit fields are emitted as one bitfield.
                let id = event._bitfield & 0xffff;
                let value_type = (event._bitfield >> 16) & 0xffff;
                if id == SPEI_RECOGNITION.0
                    && value_type == SPET_LPARAM_IS_OBJECT.0
                    && event.lParam.0 != 0
                {
                    // Owning the event's reference performs the SpClearEvent release.
                    let object = IUnknown::from_raw(event.lParam.0 as *mut _);
                    let result: ISpRecoResult =
                        object.cast().map_err(|_| SttError::OnDeviceFailed)?;
                    let mut text = PWSTR::null();
                    result
                        .GetText(0, u32::MAX, true, &mut text, None)
                        .map_err(|_| SttError::OnDeviceFailed)?;
                    if !text.is_null() {
                        let phrase = text.to_string();
                        CoTaskMemFree(Some(text.0.cast()));
                        phrases.push(phrase.map_err(|_| SttError::OnDeviceFailed)?);
                    }
                } else if id == SPEI_END_SR_STREAM.0 {
                    return (event.lParam.0 as i32 >= 0)
                        .then(|| phrases.join(" "))
                        .ok_or(SttError::OnDeviceFailed);
                }
            }
        }
    }
    Err(SttError::OnDeviceFailed)
}
