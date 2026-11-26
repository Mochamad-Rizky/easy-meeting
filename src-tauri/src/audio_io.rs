//! Real audio devices: microphone capture and the BlackHole virtual-mic output.

use em_core::error::{AppError, ErrorCode};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use em_core::audio::mixer::OutputMixer;
use em_core::audio::pcm::downmix_to_mono;
use tokio::sync::mpsc;

pub const BLACKHOLE_NAME: &str = "BlackHole 2ch";
/// Up to 2 minutes of queued translation audio.
const MAX_TRANSLATION_SECS: usize = 120;

#[derive(Debug, Clone, Default)]
pub struct DeviceProbe {
    pub blackhole_found: bool,
    pub input_device: Option<String>,
    pub speaker_warning: bool,
}

pub fn find_output_device(name_contains: &str) -> Option<cpal::Device> {
    cpal::default_host().output_devices().ok()?.find(|d| d.to_string().contains(name_contains))
}

pub fn default_input() -> anyhow::Result<cpal::Device> {
    cpal::default_host().default_input_device().ok_or_else(|| AppError::code(ErrorCode::MicMissing).into())
}

/// Virtual devices (BlackHole) must never be used as the mic: the app would
/// re-translate its own output into the meeting.
pub fn is_virtual_mic(name: &str) -> bool {
    name.to_lowercase().contains("blackhole")
}

/// True when the system output looks like built-in speakers (echo risk).
pub fn is_speaker_output() -> bool {
    cpal::default_host()
        .default_output_device()
        .map(|d| d.to_string().to_lowercase().contains("speaker"))
        .unwrap_or(false)
}

pub fn probe() -> DeviceProbe {
    DeviceProbe {
        blackhole_found: find_output_device(BLACKHOLE_NAME).is_some(),
        input_device: default_input().ok().map(|d| d.to_string()),
        speaker_warning: is_speaker_output(),
    }
}

/// Is this stream error fatal for the device, or a momentary glitch to ignore?
/// Underruns/overruns (Xrun) happen when the system is briefly busy; the stream keeps
/// running, so treating them as a lost device would wrongly drop the user to Text mode.
pub fn is_device_lost(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated | cpal::ErrorKind::DeviceChanged
    )
}

#[derive(Debug, Clone)]
pub enum AudioError {
    Input(String),
    Output(String),
}

/// Owns the cpal streams on a dedicated thread (streams are not `Send`).
pub struct AudioStreams {
    stop_tx: std::sync::mpsc::Sender<()>,
    join: Option<JoinHandle<()>>,
}

impl AudioStreams {
    pub fn stop(mut self) {
        let _ = self.stop_tx.send(());
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub struct StartedAudio {
    pub streams: AudioStreams,
    pub mic_hz: u32,
    pub out_hz: u32,
    pub mixer: OutputMixer,
    pub blackhole: bool,
}

/// Open the default mic (mono blocks go to `mic_tx`) and, if present, BlackHole
/// (fed from the returned mixer).
pub fn start_audio(
    mic_tx: mpsc::Sender<Vec<f32>>,
    err_tx: mpsc::UnboundedSender<AudioError>,
) -> anyhow::Result<StartedAudio> {
    let (init_tx, init_rx) = std::sync::mpsc::channel::<anyhow::Result<(u32, u32, OutputMixer, bool)>>();
    let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
    let join = std::thread::Builder::new().name("em-audio".into()).spawn(move || {
        let opened = (|| -> anyhow::Result<_> {
            let input = default_input()?;
            if is_virtual_mic(&input.to_string()) {
                return Err(AppError::new(ErrorCode::InputIsVirtualMic, &input).into());
            }
            let in_cfg = input.default_input_config()?;
            if in_cfg.sample_format() != SampleFormat::F32 {
                return Err(
                    AppError::new(ErrorCode::MicFormatUnsupported, format!("{:?}", in_cfg.sample_format())).into()
                );
            }
            let in_ch = in_cfg.channels();
            let mic_hz = in_cfg.sample_rate();
            let in_err = err_tx.clone();
            let in_stream = input.build_input_stream::<f32, _, _>(
                in_cfg.config(),
                move |data, _| {
                    let _ = mic_tx.try_send(downmix_to_mono(data, in_ch));
                },
                move |e| {
                    if is_device_lost(e.kind()) {
                        let _ = in_err.send(AudioError::Input(e.to_string()));
                    } else {
                        tracing::debug!("mic stream glitch: {e}");
                    }
                },
                None,
            )?;
            in_stream.play()?;

            let (out_stream, out_hz, mixer, blackhole) = match find_output_device(BLACKHOLE_NAME) {
                Some(dev) => {
                    let cfg = dev.default_output_config()?;
                    if cfg.sample_format() != SampleFormat::F32 {
                        anyhow::bail!("Format BlackHole {:?} belum didukung", cfg.sample_format());
                    }
                    let hz = cfg.sample_rate();
                    let ch = cfg.channels();
                    let mixer = OutputMixer::new(hz as usize * MAX_TRANSLATION_SECS, hz);
                    let m = mixer.clone();
                    let out_err = err_tx.clone();
                    let s = dev.build_output_stream::<f32, _, _>(
                        cfg.config(),
                        move |data, _| m.fill(data, ch),
                        move |e| {
                            if is_device_lost(e.kind()) {
                                let _ = out_err.send(AudioError::Output(e.to_string()));
                            } else {
                                tracing::debug!("virtual mic stream glitch: {e}");
                            }
                        },
                        None,
                    )?;
                    s.play()?;
                    // The user's own speakers/headphones, for the optional monitor (FR-OUT-13).
                    let monitor = cpal::default_host()
                        .default_output_device()
                        .filter(|d| !is_virtual_mic(&d.to_string()))
                        .and_then(|d| {
                            let dcfg = d.default_output_config().ok()?;
                            if dcfg.sample_format() != SampleFormat::F32 {
                                return None;
                            }
                            let mut c = dcfg.config();
                            c.sample_rate = hz;
                            let mch = c.channels;
                            let mm = mixer.clone();
                            let st = d
                                .build_output_stream::<f32, _, _>(
                                    c,
                                    move |data, _| mm.fill_monitor(data, mch),
                                    |e| tracing::warn!("monitor output: {e}"),
                                    None,
                                )
                                .map_err(|e| tracing::warn!("monitor unavailable: {e}"))
                                .ok()?;
                            st.play().ok()?;
                            Some(st)
                        });
                    (Some((s, monitor)), hz, mixer, true)
                }
                None => (None, 48_000, OutputMixer::new(48_000, 48_000), false),
            };
            Ok((in_stream, out_stream, mic_hz, out_hz, mixer, blackhole))
        })();
        match opened {
            Ok((in_stream, out_stream, mic_hz, out_hz, mixer, blackhole)) => {
                let _ = init_tx.send(Ok((mic_hz, out_hz, mixer, blackhole)));
                let _ = stop_rx.recv();
                drop(out_stream);
                drop(in_stream);
            }
            Err(e) => {
                let _ = init_tx.send(Err(e));
            }
        }
    })?;
    let (mic_hz, out_hz, mixer, blackhole) = init_rx.recv()??;
    Ok(StartedAudio { streams: AudioStreams { stop_tx, join: Some(join) }, mic_hz, out_hz, mixer, blackhole })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glitches_are_not_a_lost_device() {
        assert!(!is_device_lost(cpal::ErrorKind::Xrun));
        assert!(!is_device_lost(cpal::ErrorKind::BackendError));
        assert!(is_device_lost(cpal::ErrorKind::DeviceNotAvailable));
        assert!(is_device_lost(cpal::ErrorKind::StreamInvalidated));
    }

    #[test]
    fn detects_virtual_mic_names() {
        assert!(is_virtual_mic("BlackHole 2ch"));
        assert!(is_virtual_mic("blackhole 16ch"));
        assert!(!is_virtual_mic("MacBook Pro Microphone"));
        assert!(!is_virtual_mic("AirPods Pro"));
    }
}
