use std::io::Cursor;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::SttError;

pub const RATE: u32 = 16_000;

pub fn decode_recording(audio: Vec<u8>) -> Result<Vec<f32>, SttError> {
    let extension = if audio.starts_with(b"RIFF") {
        "wav"
    } else {
        "m4a"
    };
    let stream = MediaSourceStream::new(Box::new(Cursor::new(audio)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let fail = |_| SttError::OnDeviceFailed;
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(fail)?
        .format;
    let track = format.default_track().ok_or(SttError::OnDeviceFailed)?;
    let id = track.id;
    let params = &track.codec_params;
    let mut decoder = symphonia::default::get_codecs()
        .make(params, &DecoderOptions::default())
        .map_err(fail)?;
    let mut mono = Vec::new();
    let mut input_rate = 0;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(_) => return Err(SttError::OnDeviceFailed),
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = decoder.decode(&packet).map_err(fail)?;
        let spec = *decoded.spec();
        if !(8_000..=96_000).contains(&spec.rate) || (input_rate != 0 && spec.rate != input_rate) {
            return Err(SttError::OnDeviceFailed);
        }
        input_rate = spec.rate;
        let channels = spec.channels.count();
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        mono.extend(
            buffer
                .samples()
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32),
        );
        if mono.len() > input_rate as usize * 123 {
            return Err(SttError::OnDeviceFailed);
        }
    }
    if mono.is_empty() {
        return Err(SttError::OnDeviceFailed);
    }
    if input_rate == RATE {
        return Ok(mono);
    }
    let step = f64::from(input_rate) / f64::from(RATE);
    let length = (mono.len() as f64 / step).floor() as usize;
    Ok((0..length)
        .map(|index| {
            let position = index as f64 * step;
            let left = position as usize;
            let right = (left + 1).min(mono.len() - 1);
            mono[left] + (mono[right] - mono[left]) * (position - left as f64) as f32
        })
        .collect())
}
