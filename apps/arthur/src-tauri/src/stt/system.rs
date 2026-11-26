use super::{selection::SpeechLanguage, SttError, SystemStatus};
use crate::async_util::BoxFuture;
use std::path::Path;

pub trait SystemRecognizer: Send + Sync {
    fn availability(&self, language: SpeechLanguage) -> BoxFuture<'_, SystemStatus>;

    fn recognize<'a>(
        &'a self,
        path: &'a Path,
        audio: &'a [u8],
        language: SpeechLanguage,
    ) -> BoxFuture<'a, Result<String, SttError>>;
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct Unavailable;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl SystemRecognizer for Unavailable {
    fn availability(&self, _: SpeechLanguage) -> BoxFuture<'_, SystemStatus> {
        Box::pin(async { SystemStatus::Unavailable })
    }

    fn recognize<'a>(
        &'a self,
        _: &'a Path,
        _: &'a [u8],
        _: SpeechLanguage,
    ) -> BoxFuture<'a, Result<String, SttError>> {
        Box::pin(async { Err(SttError::System(SystemStatus::Unavailable)) })
    }
}

#[cfg(target_os = "ios")]
mod ios {
    use super::*;
    use std::ffi::{c_char, CStr, CString};
    use std::sync::OnceLock;
    use tokio::sync::oneshot;

    type Outcome = (i32, String);
    type Reply = oneshot::Sender<Outcome>;
    type Completion = extern "C" fn(usize, i32, *const c_char);
    type Dispatch = extern "C" fn(*const c_char, *const c_char, usize, Completion);
    static DISPATCH: OnceLock<Dispatch> = OnceLock::new();

    #[no_mangle]
    pub extern "C" fn arthur_install_ios_system_speech(dispatch: Dispatch) {
        let _ = DISPATCH.set(dispatch);
    }

    extern "C" fn complete(context: usize, code: i32, text: *const c_char) {
        // The Swift bridge completes each request once and retains the text for this callback.
        let sender = unsafe { Box::from_raw(context as *mut Reply) };
        let text = if text.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned()
        };
        let _ = sender.send((code, text));
    }

    async fn call(locale: &str, path: Option<&Path>) -> Result<Outcome, SttError> {
        let dispatch = DISPATCH
            .get()
            .ok_or(SttError::System(SystemStatus::Unavailable))?;
        let locale = CString::new(locale).map_err(|_| SttError::OnDeviceFailed)?;
        let path = path
            .map(|path| {
                CString::new(path.to_str().ok_or(SttError::OnDeviceFailed)?)
                    .map_err(|_| SttError::OnDeviceFailed)
            })
            .transpose()?;
        let (sender, reply) = oneshot::channel();
        dispatch(
            locale.as_ptr(),
            path.as_ref().map_or(std::ptr::null(), |path| path.as_ptr()),
            Box::into_raw(Box::new(sender)) as usize,
            complete,
        );
        reply.await.map_err(|_| SttError::OnDeviceFailed)
    }

    fn status(code: i32) -> SystemStatus {
        match code {
            0 => SystemStatus::Ready,
            2 => SystemStatus::UnsupportedLanguage,
            3 => SystemStatus::PermissionDenied,
            _ => SystemStatus::Unavailable,
        }
    }

    pub struct IosSystemSpeech;
    impl SystemRecognizer for IosSystemSpeech {
        fn availability(&self, language: SpeechLanguage) -> BoxFuture<'_, SystemStatus> {
            Box::pin(async move {
                call(language.locale(), None)
                    .await
                    .map_or(SystemStatus::Unavailable, |(code, _)| status(code))
            })
        }

        fn recognize<'a>(
            &'a self,
            path: &'a Path,
            _: &'a [u8],
            language: SpeechLanguage,
        ) -> BoxFuture<'a, Result<String, SttError>> {
            Box::pin(async move {
                let (code, text) = call(language.locale(), Some(path)).await?;
                match code {
                    0 => Ok(text),
                    4 => Err(SttError::OnDeviceFailed),
                    code => Err(SttError::System(status(code))),
                }
            })
        }
    }
}
#[cfg(target_os = "ios")]
pub use ios::IosSystemSpeech;
