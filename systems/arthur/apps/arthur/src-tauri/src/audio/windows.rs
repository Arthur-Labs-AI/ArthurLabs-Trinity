//! WASAPI input through CPAL. The stream lives on one worker until finalization.
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use tokio::sync::oneshot;
use windows::core::{w, PCWSTR};
use windows::Devices::Enumeration::{DeviceAccessInformation, DeviceAccessStatus, DeviceClass};
use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

use crate::async_util::BoxFuture;

use super::error::VoiceError;
use super::recorder::{MicrophonePermission, Recorder, VoicePhase, VoiceStatus};

const LIMIT_SECONDS: usize = 120;
const WAIT: Duration = Duration::from_millis(40);
const STALLED: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct WindowsRecorder {
    session: Mutex<Option<Session>>,
}

struct Session {
    input: Arc<Mutex<Input>>,
    finish: mpsc::Sender<bool>,
    worker: JoinHandle<Result<(), VoiceError>>,
}

struct Input {
    status: VoiceStatus,
    samples: Vec<i16>,
    last_input: Instant,
}

fn microphone_permission() -> MicrophonePermission {
    let status = DeviceAccessInformation::CreateFromDeviceClass(DeviceClass::AudioCapture)
        .and_then(|device| device.CurrentStatus());
    match status {
        Ok(DeviceAccessStatus::DeniedByUser | DeviceAccessStatus::DeniedBySystem) => {
            MicrophonePermission::DeniedPermanently
        }
        Ok(DeviceAccessStatus::Allowed) => MicrophonePermission::Granted,
        _ => MicrophonePermission::Unknown,
    }
}

impl Recorder for WindowsRecorder {
    fn start<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, Result<(), VoiceError>> {
        Box::pin(async move {
            let reply = {
                let mut session = self
                    .session
                    .lock()
                    .map_err(|_| VoiceError::RecordingFailed)?;
                if session.is_some() {
                    return Err(VoiceError::AlreadyRecording);
                }
                let input = Arc::new(Mutex::new(Input {
                    status: VoiceStatus::phase(VoicePhase::Starting),
                    samples: Vec::new(),
                    last_input: Instant::now(),
                }));
                let worker_input = input.clone();
                let target = path.to_owned();
                let (finish, stop) = mpsc::channel();
                let (started, reply) = oneshot::channel();
                let worker = std::thread::Builder::new()
                    .name("arthur-microphone".into())
                    .spawn(move || record(target, worker_input, stop, started))
                    .map_err(|_| VoiceError::RecordingFailed)?;
                *session = Some(Session {
                    input,
                    finish,
                    worker,
                });
                reply
            };
            let result = reply.await.unwrap_or(Err(VoiceError::RecordingFailed));
            if result.is_err() {
                let _ = self.complete(false).await;
            }
            result
        })
    }

    fn stop(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(self.complete(true))
    }

    fn cancel(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(async {
            let _ = self.complete(false).await;
            Ok(())
        })
    }

    fn permission(&self) -> BoxFuture<'_, Result<MicrophonePermission, VoiceError>> {
        Box::pin(async { Ok(microphone_permission()) })
    }

    fn status(&self) -> BoxFuture<'_, Result<VoiceStatus, VoiceError>> {
        Box::pin(async {
            let session = self
                .session
                .lock()
                .map_err(|_| VoiceError::RecordingFailed)?;
            let Some(session) = session.as_ref() else {
                return Ok(VoiceStatus::phase(VoicePhase::Idle));
            };
            let input = session
                .input
                .lock()
                .map_err(|_| VoiceError::RecordingFailed)?;
            Ok(input.status)
        })
    }

    fn open_settings(&self) -> BoxFuture<'_, Result<(), VoiceError>> {
        Box::pin(async {
            let result = unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    w!("ms-settings:privacy-microphone"),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
            if result.0 as isize > 32 {
                Ok(())
            } else {
                Err(VoiceError::Unavailable)
            }
        })
    }
}

impl WindowsRecorder {
    async fn complete(&self, save: bool) -> Result<(), VoiceError> {
        let session = self
            .session
            .lock()
            .map_err(|_| VoiceError::RecordingFailed)?
            .take()
            .ok_or(VoiceError::NotRecording)?;
        let _ = session.finish.send(save);
        tokio::task::spawn_blocking(move || session.worker.join())
            .await
            .map_err(|_| VoiceError::RecordingFailed)?
            .map_err(|_| VoiceError::RecordingFailed)?
    }
}

fn record(
    path: PathBuf,
    input: Arc<Mutex<Input>>,
    stop: mpsc::Receiver<bool>,
    started: oneshot::Sender<Result<(), VoiceError>>,
) -> Result<(), VoiceError> {
    if microphone_permission() == MicrophonePermission::DeniedPermanently {
        let _ = started.send(Err(VoiceError::MicrophonePermissionDenied));
        return Ok(());
    }
    let Some((stream, rate)) = start_input(&input) else {
        let error = if microphone_permission() == MicrophonePermission::DeniedPermanently {
            VoiceError::MicrophonePermissionDenied
        } else {
            VoiceError::RecordingFailed
        };
        let _ = started.send(Err(error));
        return Ok(());
    };
    if started.send(Ok(())).is_err() {
        return Ok(());
    }

    let (save, ready) = loop {
        let request = stop.recv_timeout(WAIT);
        let mut input = input.lock().map_err(|_| VoiceError::RecordingFailed)?;
        if input.status.phase == VoicePhase::Interrupted || input.last_input.elapsed() > STALLED {
            input.status = VoiceStatus::phase(VoicePhase::Interrupted);
            return Err(VoiceError::RecordingInterrupted);
        }
        match request {
            Ok(save) => break (save, false),
            Err(mpsc::RecvTimeoutError::Disconnected) => break (false, false),
            Err(mpsc::RecvTimeoutError::Timeout)
                if input.samples.len() == rate as usize * LIMIT_SECONDS =>
            {
                input.status.phase = VoicePhase::Finalizing;
                input.status.level = 0.0;
                break (true, true);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    drop(stream);
    if !save {
        return Ok(());
    }
    let samples = std::mem::take(
        &mut input
            .lock()
            .map_err(|_| VoiceError::RecordingFailed)?
            .samples,
    );
    let result = write_wav(&path, rate, &samples).map_err(|_| VoiceError::RecordingFailed);
    if ready {
        input
            .lock()
            .map_err(|_| VoiceError::RecordingFailed)?
            .status
            .phase = if result.is_ok() {
            VoicePhase::Ready
        } else {
            VoicePhase::Failed
        };
    }
    result
}

fn start_input(input: &Arc<Mutex<Input>>) -> Option<(Stream, u32)> {
    let device = cpal::default_host().default_input_device()?;
    let supported = device.default_input_config().ok()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate.0;
    if !(8_000..=96_000).contains(&rate) || config.channels == 0 {
        return None;
    }
    let stream = match format {
        SampleFormat::F32 => stream::<f32>(&device, &config, input),
        SampleFormat::F64 => stream::<f64>(&device, &config, input),
        SampleFormat::I8 => stream::<i8>(&device, &config, input),
        SampleFormat::I16 => stream::<i16>(&device, &config, input),
        SampleFormat::I32 => stream::<i32>(&device, &config, input),
        SampleFormat::I64 => stream::<i64>(&device, &config, input),
        SampleFormat::U8 => stream::<u8>(&device, &config, input),
        SampleFormat::U16 => stream::<u16>(&device, &config, input),
        SampleFormat::U32 => stream::<u32>(&device, &config, input),
        SampleFormat::U64 => stream::<u64>(&device, &config, input),
        _ => return None,
    }
    .ok()?;
    {
        let mut input = input.lock().ok()?;
        input.status = VoiceStatus::phase(VoicePhase::Recording);
        input.last_input = Instant::now();
    }
    stream.play().ok()?;
    Some((stream, rate))
}

fn stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    input: &Arc<Mutex<Input>>,
) -> Result<Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let data = input.clone();
    let error = input.clone();
    let rate = config.sample_rate.0 as usize;
    let channels = usize::from(config.channels);
    device.build_input_stream(
        config,
        move |frames: &[T], _| {
            let Ok(mut input) = data.lock() else {
                return;
            };
            if input.status.phase != VoicePhase::Recording || frames.is_empty() {
                return;
            }
            input.last_input = Instant::now();
            let remaining = rate * LIMIT_SECONDS - input.samples.len();
            let mut peak = 0.0f32;
            for frame in frames.chunks_exact(channels).take(remaining) {
                let value =
                    frame.iter().copied().map(f32::from_sample).sum::<f32>() / channels as f32;
                let sample = value.clamp(-1.0, 1.0);
                peak = peak.max(sample.abs());
                input.samples.push(i16::from_sample(sample));
            }
            input.status.elapsed_ms = ((input.samples.len() as u64 * 1000) / rate as u64) as u32;
            input.status.level = peak;
        },
        move |_| {
            if let Ok(mut input) = error.lock() {
                input.status = VoiceStatus::phase(VoicePhase::Interrupted);
            }
        },
        None,
    )
}

fn write_wav(path: &Path, rate: u32, samples: &[i16]) -> std::io::Result<()> {
    let mut file = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
    let bytes = (samples.len() * 2) as u32;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0")?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&(rate * 2).to_le_bytes())?;
    file.write_all(b"\x02\0\x10\0data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for &sample in samples {
        file.write_all(&sample.to_le_bytes())?;
    }
    file.flush()
}
