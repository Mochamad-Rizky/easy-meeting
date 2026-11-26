//! AppleHelper against a fake helper (python3) that speaks the same protocol.
use std::path::PathBuf;
use std::time::Duration;

use em_core::apple::helper::{AppleHelper, SpeechEvent};
use em_core::apple::protocol::Pace;

const FAKE: &str = r#"
import json, sys
def out(o): print(json.dumps(o), flush=True)
out({"event": "ready", "protocol": int(sys.argv[1]) if len(sys.argv) > 1 else 2})
audio = 0
for line in sys.stdin:
    c = json.loads(line)
    if c["cmd"] == "translate":
        if c["text"] == "boom": out({"event": "error", "id": c["id"], "message": "nope"})
        else: out({"event": "translation", "id": c["id"], "text": "T:" + c["text"] + ":" + c["target"]})
    elif c["cmd"] == "audio":
        audio += 1
        if audio == 1: out({"event": "partial", "text": "ha"})
        if audio == 3: out({"event": "final", "text": "halo semua"})
    elif c["cmd"] == "speak":
        out({"event": "speech_audio", "id": c["id"], "pcm": "AQD+/w==", "rate": 22050})
        out({"event": "speech_done", "id": c["id"]})
    elif c["cmd"] == "start_speech":
        if c.get("stream") == "them": out({"event": "speech_ready", "stream": "them", "locale": c["locale"]})
        else: out({"event": "partial", "text": "locale=" + c["locale"]})
    elif c["cmd"] == "start_tap":
        if c["bundle_ids"] == ["none"]: out({"event": "tap_failed", "message": "no matching audio process"})
        else:
            out({"event": "tap_started", "apps": c["bundle_ids"]})
            out({"event": "partial", "stream": "them", "text": "明日"})
            out({"event": "final", "stream": "them", "text": "明日送ります"})
"#;

fn fake() -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("em-fake-helper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("fake.py");
    std::fs::write(&script, FAKE).unwrap();
    (PathBuf::from("/usr/bin/python3"), script)
}

async fn next(rx: &mut tokio::sync::mpsc::UnboundedReceiver<SpeechEvent>) -> SpeechEvent {
    tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.expect("timeout").expect("closed")
}

#[tokio::test]
async fn translate_matches_replies_by_id() {
    let (py, script) = fake();
    let (h, _rx) = AppleHelper::spawn(&py, &[script.to_str().unwrap()]).unwrap();
    let (a, b) = tokio::join!(h.translate("satu", "id", "ja"), h.translate("dua", "id", "en"));
    assert_eq!(a.unwrap(), "T:satu:ja");
    assert_eq!(b.unwrap(), "T:dua:en");
    assert!(h.translate("boom", "id", "ja").await.unwrap_err().to_string().contains("nope"));
}

#[tokio::test]
async fn speech_events_flow_from_audio() {
    let (py, script) = fake();
    let (h, mut rx) = AppleHelper::spawn(&py, &[script.to_str().unwrap()]).unwrap();
    h.start_speech("id-ID", Pace::Live);
    assert_eq!(next(&mut rx).await, SpeechEvent::Partial("locale=id-ID".into()));
    for _ in 0..3 {
        h.send_audio(&[0i16; 1600]);
    }
    assert_eq!(next(&mut rx).await, SpeechEvent::Partial("ha".into()));
    assert_eq!(next(&mut rx).await, SpeechEvent::Final("halo semua".into()));
}

#[tokio::test]
async fn speak_streams_audio_then_done() {
    let (py, script) = fake();
    let (h, mut rx) = AppleHelper::spawn(&py, &[script.to_str().unwrap()]).unwrap();
    let id = h.speak("はい", "ja");
    assert_eq!(next(&mut rx).await, SpeechEvent::Audio { id, samples: vec![1, -2], rate: 22050 });
    assert_eq!(next(&mut rx).await, SpeechEvent::SpeechDone { id });
}

#[tokio::test]
async fn exit_fails_pending_and_reports() {
    let (h, mut rx) = AppleHelper::spawn(&PathBuf::from("/bin/sh"), &["-c", "exit 0"]).unwrap();
    assert!(h.translate("x", "id", "ja").await.is_err());
    assert_eq!(next(&mut rx).await, SpeechEvent::Exited);
}

#[tokio::test]
async fn missing_binary_is_an_error() {
    assert!(AppleHelper::spawn(&PathBuf::from("/nonexistent/helper"), &[]).is_err());
}

/// Real Swift helper: `cargo test -p em-core --test apple_helper_fake -- --ignored`
/// (build it first: `swift build -c release --package-path apple-helper`).
#[tokio::test]
#[ignore]
async fn real_helper_translates_id_to_ja() {
    let exe = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apple-helper/.build/release/EasyMeetingApple"));
    let (h, _rx) = AppleHelper::spawn(&exe, &[]).unwrap();
    let ja = h.translate("Saya akan mengirimkan dokumennya besok pagi.", "id", "ja").await.unwrap();
    println!("ja: {ja}");
    assert!(ja.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)), "not Japanese: {ja}");
}

/// Full chain through the real helper: Indonesian speech → final text → Japanese → system voice.
#[tokio::test]
#[ignore]
async fn real_helper_dictation_translation_and_voice() {
    let exe = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apple-helper/.build/release/EasyMeetingApple"));
    let wav = std::env::temp_dir().join(format!("em-id-{}.wav", std::process::id()));
    let ok = std::process::Command::new("say")
        .args([
            "-v",
            "Damayanti",
            "-o",
            wav.to_str().unwrap(),
            "--data-format=LEI16@16000",
            "Saya akan mengirimkan dokumennya besok pagi.",
        ])
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let bytes = std::fs::read(&wav).unwrap();
    // skip the 4 KB WAV header region generously; find "data" chunk
    let data_at = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
    let samples: Vec<i16> = bytes[data_at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();

    let (h, mut rx) = AppleHelper::spawn(&exe, &[]).unwrap();
    h.start_speech("id-ID", Pace::Live);
    tokio::time::sleep(Duration::from_millis(800)).await;
    let t0 = std::time::Instant::now();
    for c in samples.chunks(1600).chain(std::iter::repeat_n(&[0i16; 1600][..], 15)) {
        h.send_audio(c);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let final_text = loop {
        match tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.unwrap().unwrap() {
            SpeechEvent::Final(t) => break t,
            SpeechEvent::Error(e) => panic!("helper error: {e}"),
            _ => {}
        }
    };
    println!("final ({:?}): {final_text}", t0.elapsed());
    assert!(final_text.to_lowercase().contains("dokumen"), "{final_text}");
    let ja = h.translate(&format!("{final_text}."), "id", "ja").await.unwrap();
    println!("ja: {ja}");
    let id = h.speak(&ja, "ja");
    let mut got = 0usize;
    loop {
        match tokio::time::timeout(Duration::from_secs(10), rx.recv()).await.unwrap().unwrap() {
            SpeechEvent::Audio { id: i, samples, .. } if i == id => got += samples.len(),
            SpeechEvent::SpeechDone { id: i } if i == id => break,
            _ => {}
        }
    }
    println!("system voice samples: {got}");
    assert!(got > 10_000);
    let _ = std::fs::remove_file(&wav);
}

#[tokio::test]
async fn participant_stream_and_tap_events() {
    let (py, script) = fake();
    let (h, mut rx) = AppleHelper::spawn(&py, &[script.to_str().unwrap()]).unwrap();
    h.start_them_speech("ja-JP", Pace::Sentence);
    assert_eq!(next(&mut rx).await, SpeechEvent::SpeechReady { stream: em_core::apple::protocol::Stream::Them });
    h.start_tap(&["us.zoom.xos".into()], &[]);
    assert_eq!(next(&mut rx).await, SpeechEvent::TapStarted(vec!["us.zoom.xos".into()]));
    assert_eq!(next(&mut rx).await, SpeechEvent::ThemPartial("明日".into()));
    assert_eq!(next(&mut rx).await, SpeechEvent::ThemFinal("明日送ります".into()));
    h.start_tap(&["none".into()], &[]);
    assert_eq!(next(&mut rx).await, SpeechEvent::TapFailed("no matching audio process".into()));
}

#[tokio::test]
async fn old_helper_protocol_is_reported() {
    let (py, script) = fake();
    let (_h, mut rx) = AppleHelper::spawn(&py, &[script.to_str().unwrap(), "1"]).unwrap();
    match next(&mut rx).await {
        SpeechEvent::Error(m) => assert!(m.contains("protocol 1"), "{m}"),
        other => panic!("{other:?}"),
    }
}
