//! Cloud provider adapters against a local fake server. No real API keys, no network.

use std::time::Duration;

use em_core::error::ErrorCode;
use em_core::provider::mt::{translate, MtRequest};
use em_core::provider::tts::{synthesize, TtsQueue};
use em_core::provider::{Api, Endpoint, Formality};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serve one request with `status` and `body`; returns the base URL and the raw request.
async fn serve_once(
    status: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    delay: Duration,
) -> (String, tokio::task::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = vec![0u8; 65536];
        let mut req = Vec::new();
        loop {
            let n = s.read(&mut buf).await.unwrap();
            req.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&req);
            if let Some(i) = text.find("\r\n\r\n") {
                let len = text[..i]
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                if req.len() >= i + 4 + len {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        tokio::time::sleep(delay).await;
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(head.as_bytes()).await;
        let _ = s.write_all(&body).await;
        String::from_utf8_lossy(&req).to_string()
    });
    (url, h)
}

fn ep(api: Api, base: &str) -> Endpoint {
    Endpoint {
        id: "test".into(),
        name: "Test".into(),
        api,
        base_url: base.into(),
        allowed_hosts: vec!["127.0.0.1".into()],
        key: Some("sk-test-key".into()),
        mt_model: "m1".into(),
        tts_model: "t1".into(),
        tts_voice: "v1".into(),
        s2s_model: String::new(),
    }
}

fn req<'a>(ctx: &'a [String]) -> MtRequest<'a> {
    MtRequest {
        text: "Baik, saya kirim besok.",
        source: "id",
        target: "ja",
        formality: Formality::Polite,
        context: ctx,
    }
}

const T: Duration = Duration::from_secs(3);

#[tokio::test]
async fn openai_compatible_chat_translation() {
    let body =
        br#"{"choices":[{"message":{"content":"\u300c\u627f\u77e5\u3057\u307e\u3057\u305f\u3002\u300d"}}]}"#.to_vec();
    let (url, h) = serve_once("200 OK", "application/json", body, Duration::ZERO).await;
    let ctx = vec!["Halo.".to_string()];
    let out = translate(&ep(Api::OpenAiCompatible, &url), &req(&ctx), T).await.unwrap();
    assert_eq!(out, "承知しました。");
    let raw = h.await.unwrap();
    assert!(raw.starts_with("POST /chat/completions "), "{raw}");
    assert!(raw.to_lowercase().contains("authorization: bearer sk-test-key"));
    assert!(raw.contains("\"model\":\"m1\""));
    assert!(raw.contains("Baik, saya kirim besok."));
    assert!(raw.contains("- Halo."), "context is sent");
}

#[tokio::test]
async fn gemini_translation_uses_header_key_not_query() {
    let body = br#"{"candidates":[{"content":{"parts":[{"text":"Sure, "},{"text":"tomorrow."}]}}]}"#.to_vec();
    let (url, h) = serve_once("200 OK", "application/json", body, Duration::ZERO).await;
    let out = translate(&ep(Api::Gemini, &url), &req(&[]), T).await.unwrap();
    assert_eq!(out, "Sure, tomorrow.");
    let raw = h.await.unwrap();
    assert!(raw.starts_with("POST /models/m1:generateContent "), "{raw}");
    assert!(raw.to_lowercase().contains("x-goog-api-key: sk-test-key"));
    assert!(!raw.contains("key=sk-test-key"));
}

#[tokio::test]
async fn deepl_translation() {
    let body = br#"{"translations":[{"text":"\u660e\u65e5\u9001\u308a\u307e\u3059\u3002"}]}"#.to_vec();
    let (url, h) = serve_once("200 OK", "application/json", body, Duration::ZERO).await;
    let out = translate(&ep(Api::DeepL, &url), &req(&[]), T).await.unwrap();
    assert_eq!(out, "明日送ります。");
    let raw = h.await.unwrap();
    assert!(raw.contains("DeepL-Auth-Key sk-test-key"));
    assert!(raw.contains("\"target_lang\":\"JA\""));
    assert!(raw.contains("\"formality\":\"prefer_more\""));
}

#[tokio::test]
async fn http_errors_map_to_codes() {
    for (status, code) in [
        ("401 Unauthorized", ErrorCode::ProviderAuth),
        ("429 Too Many Requests", ErrorCode::ProviderQuota),
        ("503 Service Unavailable", ErrorCode::ProviderNetwork),
    ] {
        let (url, _h) = serve_once(status, "application/json", b"{\"error\":\"x\"}".to_vec(), Duration::ZERO).await;
        let e = translate(&ep(Api::OpenAiCompatible, &url), &req(&[]), T).await.unwrap_err();
        assert_eq!(e.code, code, "{status}");
        assert!(!e.detail.contains("sk-test-key"));
    }
}

#[tokio::test]
async fn slow_provider_times_out() {
    let (url, _h) = serve_once("200 OK", "application/json", b"{}".to_vec(), Duration::from_secs(2)).await;
    let e = translate(&ep(Api::OpenAiCompatible, &url), &req(&[]), Duration::from_millis(300)).await.unwrap_err();
    assert_eq!(e.code, ErrorCode::ProviderTimeout);
}

#[tokio::test]
async fn blocked_host_is_never_contacted() {
    let mut e = ep(Api::OpenAiCompatible, "http://127.0.0.1:9");
    e.allowed_hosts = vec!["api.openai.com".into()];
    assert_eq!(translate(&e, &req(&[]), T).await.unwrap_err().code, ErrorCode::ProviderHostBlocked);
}

#[tokio::test]
async fn openai_and_elevenlabs_tts_stream_pcm() {
    let pcm: Vec<u8> = [1i16, -2, 300].iter().flat_map(|s| s.to_le_bytes()).collect();
    for (api, path) in [
        (Api::OpenAiCompatible, "POST /audio/speech "),
        (Api::ElevenLabs, "POST /text-to-speech/v1/stream?output_format=pcm_24000 "),
    ] {
        let (url, h) = serve_once("200 OK", "application/octet-stream", pcm.clone(), Duration::ZERO).await;
        let mut got = Vec::new();
        synthesize(&ep(api, &url), "承知しました。", "ja", T, |c| {
            got.extend(c);
            true
        })
        .await
        .unwrap();
        assert_eq!(got, vec![1, -2, 300], "{api:?}");
        assert!(h.await.unwrap().starts_with(path), "{api:?}");
    }
}

#[tokio::test]
async fn gemini_tts_decodes_inline_audio() {
    let body = br#"{"candidates":[{"content":{"parts":[{"inlineData":{"mimeType":"audio/L16;rate=24000","data":"AQD+/w=="}}]}}]}"#.to_vec();
    let (url, h) = serve_once("200 OK", "application/json", body, Duration::ZERO).await;
    let mut got = Vec::new();
    synthesize(&ep(Api::Gemini, &url), "hi", "en", T, |c| {
        got.extend(c);
        true
    })
    .await
    .unwrap();
    assert_eq!(got, vec![1, -2]);
    let raw = h.await.unwrap();
    assert!(raw.contains("\"responseModalities\":[\"AUDIO\"]"));
    assert!(raw.contains("\"voiceName\":\"v1\""));
}

#[tokio::test]
async fn tts_queue_reports_failures_for_fallback() {
    let (url, _h) = serve_once("401 Unauthorized", "application/json", b"{}".to_vec(), Duration::ZERO).await;
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fail_tx, mut fail_rx) = tokio::sync::mpsc::unbounded_channel();
    let q = TtsQueue::spawn(ep(Api::OpenAiCompatible, &url), out_tx, fail_tx);
    q.say("hello".into(), "en".into());
    let f = tokio::time::timeout(Duration::from_secs(3), fail_rx.recv()).await.unwrap().unwrap();
    assert_eq!((f.text.as_str(), f.lang.as_str(), f.error.code), ("hello", "en", ErrorCode::ProviderAuth));
    assert!(out_rx.try_recv().is_err());
}
