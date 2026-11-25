//! Talks to the real Gemini API. Run with:
//! cargo test -p em-core --test live_translate_smoke -- --ignored --nocapture
use em_core::gemini::{spawn_live_translate, ConnState, LiveConfig, LiveEvent};
use std::time::{Duration, Instant};

fn api_key() -> String {
    let out = std::process::Command::new("security")
        .args(["find-generic-password", "-s", "easy-meeting", "-a", "gemini_api_key", "-w"])
        .output()
        .expect("security");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[tokio::test]
#[ignore]
async fn live_translate_id_to_ja() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/id_sample.wav");
    let samples: Vec<i16> = hound::WavReader::open(path).unwrap().samples::<i16>().map(Result::unwrap).collect();
    let mut h = spawn_live_translate(LiveConfig::new(api_key(), "ja".into()));

    let start = Instant::now();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), h.events_rx.recv()).await.unwrap().unwrap() {
            LiveEvent::Connection(ConnState::Connected) => break,
            LiveEvent::Connection(ConnState::Failed { reason, auth }) => panic!("failed auth={auth}: {reason}"),
            _ => {}
        }
    }
    println!("connected in {:?} (header auth + sessionResumption accepted)", start.elapsed());

    let tx = h.audio_tx.clone();
    let feeder = tokio::spawn(async move {
        let silence = vec![0i16; 1600 * 20];
        for chunk in samples.chunks(1600).chain(silence.chunks(1600)) {
            let _ = tx.try_send(chunk.to_vec());
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });

    let t0 = Instant::now();
    let (mut ja_text, mut audio_samples, mut first_audio) = (String::new(), 0usize, None);
    while t0.elapsed() < Duration::from_secs(20) {
        let Ok(Some(ev)) = tokio::time::timeout(Duration::from_secs(1), h.events_rx.recv()).await else { continue };
        match ev {
            LiveEvent::InputTranscript { text, .. } => print!("[in]{text} "),
            LiveEvent::OutputTranscript { text, lang } => {
                assert_eq!(lang.as_deref(), Some("ja"));
                ja_text.push_str(&text);
            }
            LiveEvent::Audio(pcm) => {
                first_audio.get_or_insert(t0.elapsed());
                audio_samples += pcm.len();
            }
            LiveEvent::Connection(c) => println!("conn: {c:?}"),
            _ => {}
        }
        if feeder.is_finished() && audio_samples > 0 { break; }
    }
    println!("\nja: {ja_text}\nfirst audio after {first_audio:?}, {:.1}s audio", audio_samples as f32 / 24_000.0);
    assert!(!ja_text.is_empty(), "no Japanese transcript");
    assert!(audio_samples >= 24_000, "less than 1 s of audio");
    h.shutdown().await;
}
