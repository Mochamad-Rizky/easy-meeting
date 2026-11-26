//! Cloud text-to-speech. Every adapter yields PCM16 mono at 24 kHz.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use super::http::{check_url, client, send};
use super::{Api, Endpoint};
use crate::error::{AppError, AppResult, ErrorCode};

pub const TTS_HZ: u32 = 24_000;

fn bad(detail: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::ProviderBadResponse, detail)
}

/// Turn a byte stream into PCM16 LE samples, carrying an odd byte across chunks.
#[derive(Default)]
pub struct Pcm16Decoder {
    carry: Option<u8>,
}

impl Pcm16Decoder {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<i16> {
        let mut buf = Vec::with_capacity(bytes.len() + 1);
        buf.extend(self.carry.take());
        buf.extend_from_slice(bytes);
        if buf.len() % 2 == 1 {
            self.carry = buf.pop();
        }
        buf.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
    }
}

/// Synthesize `text`; `on_chunk` returning false stops early (cancel).
/// `timeout` bounds the wait for the first audio, not the whole utterance.
pub async fn synthesize(
    ep: &Endpoint,
    text: &str,
    lang: &str,
    timeout: Duration,
    mut on_chunk: impl FnMut(Vec<i16>) -> bool,
) -> AppResult<()> {
    let http = client();
    let key = ep.key.clone().unwrap_or_default();
    let req = match ep.api {
        Api::OpenAiCompatible => {
            let url = format!("{}/audio/speech", ep.base_url);
            check_url(ep, &url)?;
            http.post(url).bearer_auth(&key).json(&json!({
                "model": ep.tts_model,
                "voice": ep.tts_voice,
                "input": text,
                "response_format": "pcm",
            }))
        }
        Api::ElevenLabs => {
            let url = format!("{}/text-to-speech/{}/stream?output_format=pcm_24000", ep.base_url, ep.tts_voice);
            check_url(ep, &url)?;
            http.post(url).header("xi-api-key", &key).json(&json!({
                "text": text,
                "model_id": ep.tts_model,
                "language_code": lang,
            }))
        }
        Api::Gemini => {
            let url = format!("{}/models/{}:generateContent", ep.base_url, ep.tts_model);
            check_url(ep, &url)?;
            let body = json!({
                "contents": [{ "parts": [{ "text": text }] }],
                "generationConfig": {
                    "responseModalities": ["AUDIO"],
                    "speechConfig": { "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": ep.tts_voice } } },
                },
            });
            let resp = send(http.post(url).header("x-goog-api-key", &key).json(&body).timeout(timeout * 4)).await?;
            let v: Value = resp.json().await.map_err(bad)?;
            let data = v
                .pointer("/candidates/0/content/parts/0/inlineData/data")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("no audio"))?;
            let bytes = B64.decode(data).map_err(bad)?;
            on_chunk(Pcm16Decoder::default().push(&bytes));
            return Ok(());
        }
        Api::Apple | Api::Qwen3 | Api::DeepL => {
            return Err(AppError::new(ErrorCode::ProviderNotConfigured, format!("{} cannot speak", ep.name)))
        }
    };
    let resp = tokio::time::timeout(timeout, send(req))
        .await
        .map_err(|_| AppError::new(ErrorCode::ProviderTimeout, "no audio in time"))??;
    let mut stream = resp.bytes_stream();
    let mut dec = Pcm16Decoder::default();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(super::http::transport_error)?;
        let pcm = dec.push(&chunk);
        if !pcm.is_empty() && !on_chunk(pcm) {
            break;
        }
    }
    Ok(())
}

/// A sentence that could not be spoken by the cloud provider.
#[derive(Debug, Clone)]
pub struct TtsFailure {
    pub text: String,
    pub lang: String,
    pub error: AppError,
}

/// Speaks sentences one at a time so utterances never overlap; cancellable like `CloneQueue`.
#[derive(Clone)]
pub struct TtsQueue {
    tx: mpsc::UnboundedSender<(u64, String, String)>,
    epoch: Arc<AtomicU64>,
}

impl TtsQueue {
    /// Must run inside a tokio runtime. Audio goes to `out`; failures to `failed` (for fallback).
    pub fn spawn(
        ep: Endpoint,
        out: mpsc::UnboundedSender<Vec<i16>>,
        failed: mpsc::UnboundedSender<TtsFailure>,
    ) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(u64, String, String)>();
        let epoch = Arc::new(AtomicU64::new(0));
        let ep_epoch = epoch.clone();
        tokio::spawn(async move {
            while let Some((tag, text, lang)) = rx.recv().await {
                if tag != ep_epoch.load(Ordering::SeqCst) {
                    continue;
                }
                let started = std::time::Instant::now();
                let r = synthesize(&ep, &text, &lang, Duration::from_secs(3), |pcm| {
                    ep_epoch.load(Ordering::SeqCst) == tag && out.send(pcm).is_ok()
                })
                .await;
                match r {
                    Ok(()) => tracing::info!("{} tts {} chars in {:?}", ep.id, text.chars().count(), started.elapsed()),
                    Err(error) => {
                        tracing::warn!("{} tts failed: {error}", ep.id);
                        if tag == ep_epoch.load(Ordering::SeqCst) {
                            let _ = failed.send(TtsFailure { text, lang, error });
                        }
                    }
                }
            }
        });
        Self { tx, epoch }
    }

    pub fn say(&self, text: String, lang: String) {
        let _ = self.tx.send((self.epoch.load(Ordering::SeqCst), text, lang));
    }

    pub fn cancel(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_handles_odd_chunks() {
        let mut d = Pcm16Decoder::default();
        assert_eq!(d.push(&[1]), Vec::<i16>::new());
        assert_eq!(d.push(&[0, 254, 255, 44]), vec![1, -2]);
        assert_eq!(d.push(&[1]), vec![300]);
    }
}
