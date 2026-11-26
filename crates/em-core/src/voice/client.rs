//! HTTP client for the local voice-clone sidecar.

use std::path::Path;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::json;

#[derive(Clone)]
pub struct CloneClient {
    base_url: String,
    http: reqwest::Client,
}

impl CloneClient {
    /// `token` is the per-launch secret the sidecar requires on every request.
    pub fn new(base_url: String, token: &str) -> Self {
        let mut headers = reqwest::header::HeaderMap::new();
        let mut auth = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")).expect("token is ascii");
        auth.set_sensitive(true);
        headers.insert(reqwest::header::AUTHORIZATION, auth);
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(2))
            .build()
            .expect("reqwest client");
        Self { base_url, http }
    }

    /// True when the sidecar has its model loaded.
    pub async fn health(&self) -> anyhow::Result<bool> {
        let r = self.http.get(format!("{}/health", self.base_url)).timeout(Duration::from_secs(2)).send().await?;
        Ok(r.status().is_success())
    }

    /// Use this recording (and its transcript) as the voice to clone.
    pub async fn set_voice(&self, wav_path: &Path, ref_text: &str) -> anyhow::Result<()> {
        let r = self
            .http
            .post(format!("{}/voice", self.base_url))
            .json(&json!({ "wav_path": wav_path, "ref_text": ref_text }))
            .timeout(Duration::from_secs(60))
            .send()
            .await?;
        if !r.status().is_success() {
            anyhow::bail!("sidecar /voice {}: {}", r.status(), r.text().await.unwrap_or_default());
        }
        Ok(())
    }

    /// Stream PCM16 mono 24 kHz for `text`. `on_chunk` returning false stops early.
    pub async fn synthesize(
        &self,
        text: &str,
        lang: &str,
        mut on_chunk: impl FnMut(Vec<i16>) -> bool,
    ) -> anyhow::Result<()> {
        let r = self
            .http
            .post(format!("{}/tts", self.base_url))
            .json(&json!({ "text": text, "lang": lang }))
            .timeout(Duration::from_secs(30))
            .send()
            .await?;
        if !r.status().is_success() {
            anyhow::bail!("sidecar /tts {}: {}", r.status(), r.text().await.unwrap_or_default());
        }
        let mut stream = r.bytes_stream();
        let mut carry: Option<u8> = None;
        while let Some(bytes) = stream.next().await {
            let bytes = bytes?;
            let mut buf = Vec::with_capacity(bytes.len() + 1);
            buf.extend(carry.take());
            buf.extend_from_slice(&bytes);
            if buf.len() % 2 == 1 {
                carry = buf.pop();
            }
            if buf.is_empty() {
                continue;
            }
            let pcm = buf.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            if !on_chunk(pcm) {
                break;
            }
        }
        Ok(())
    }
}
