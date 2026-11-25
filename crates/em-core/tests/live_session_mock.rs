use em_core::gemini::{spawn_live_translate, ConnState, LiveConfig, LiveEvent};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

type Ws = WebSocketStream<TcpStream>;

async fn listener() -> (TcpListener, String) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", l.local_addr().unwrap());
    (l, url)
}

/// Accept one connection, returning the socket and the `x-goog-api-key` header.
#[allow(clippy::result_large_err)] // signature fixed by tungstenite's handshake callback
async fn accept(l: &TcpListener) -> (Ws, Option<String>) {
    let (tcp, _) = l.accept().await.unwrap();
    let key = Arc::new(Mutex::new(None));
    let k2 = key.clone();
    let ws = tokio_tungstenite::accept_hdr_async(tcp, move |req: &Request, resp: Response| {
        *k2.lock().unwrap() = req
            .headers()
            .get("x-goog-api-key")
            .map(|v| v.to_str().unwrap().to_string());
        Ok(resp)
    })
    .await
    .unwrap();
    let k = key.lock().unwrap().clone();
    (ws, k)
}

async fn next_json(ws: &mut Ws) -> Value {
    loop {
        match ws.next().await.unwrap().unwrap() {
            Message::Text(t) => return serde_json::from_str(t.as_str()).unwrap(),
            Message::Binary(b) => return serde_json::from_slice(&b).unwrap(),
            _ => continue,
        }
    }
}

fn cfg(url: &str) -> LiveConfig {
    let mut c = LiveConfig::new("k".into(), "ja".into());
    c.endpoint = url.to_string();
    c.backoff_base = Duration::from_millis(10);
    c
}

async fn wait_for(rx: &mut UnboundedReceiver<LiveEvent>, pred: impl Fn(&LiveEvent) -> bool) -> LiveEvent {
    timeout(Duration::from_secs(3), async {
        loop {
            let ev = rx.recv().await.expect("event channel closed");
            if pred(&ev) {
                return ev;
            }
        }
    })
    .await
    .expect("timed out waiting for event")
}

#[tokio::test]
async fn sends_setup_first_with_header_key() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, key) = accept(&l).await;
    assert_eq!(key.as_deref(), Some("k"));
    let setup = next_json(&mut ws).await;
    assert_eq!(setup["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "ja");
    ws.send(Message::Binary(br#"{"setupComplete":{}}"#.to_vec().into())).await.unwrap();
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Connected)).await;
    h.shutdown().await;
}

#[tokio::test]
async fn forwards_audio_and_events() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await;
    ws.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Connected)).await;
    h.audio_tx.try_send(vec![0i16; 1600]).unwrap();
    let audio = next_json(&mut ws).await;
    assert!(audio["realtimeInput"]["audio"]["data"].is_string());
    ws.send(Message::Text(r#"{"serverContent":{"outputTranscription":{"text":"はい"}}}"#.into()))
        .await
        .unwrap();
    let ev = wait_for(&mut h.events_rx, |e| matches!(e, LiveEvent::OutputTranscript { .. })).await;
    assert_eq!(ev, LiveEvent::OutputTranscript { text: "はい".into(), lang: None });
    h.shutdown().await;
}

#[tokio::test]
async fn reconnects_with_resumption_handle() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await;
    ws.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    ws.send(Message::Text(r#"{"sessionResumptionUpdate":{"newHandle":"h1","resumable":true}}"#.into()))
        .await
        .unwrap();
    wait_for(&mut h.events_rx, |e| matches!(e, LiveEvent::ResumptionHandle(_))).await;
    ws.close(None).await.unwrap();
    drop(ws);
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Reconnecting { attempt: 1 })).await;
    let (mut ws2, _) = accept(&l).await;
    let setup = next_json(&mut ws2).await;
    assert_eq!(setup["setup"]["sessionResumption"]["handle"], "h1");
    ws2.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Connected)).await;
    h.shutdown().await;
}

#[tokio::test]
async fn auth_error_is_terminal() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await;
    ws.close(Some(CloseFrame { code: CloseCode::Policy, reason: "API key not valid".into() }))
        .await
        .unwrap();
    let ev = wait_for(&mut h.events_rx, |e| matches!(e, LiveEvent::Connection(ConnState::Failed { .. }))).await;
    assert!(matches!(ev, LiveEvent::Connection(ConnState::Failed { auth: true, .. })));
    assert!(timeout(Duration::from_millis(200), l.accept()).await.is_err(), "client reconnected after auth error");
}

#[tokio::test]
async fn backlog_capped_to_one_second() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await;
    // Audio produced before the session is ready must not be replayed later.
    for _ in 0..50 {
        let _ = h.audio_tx.try_send(vec![0i16; 1600]);
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    ws.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Connected)).await;
    let mut received = 0;
    while let Ok(Some(Ok(_))) = timeout(Duration::from_millis(300), ws.next()).await {
        received += 1;
    }
    assert!(received <= 10, "sent {received} stale chunks");
    h.shutdown().await;
}

#[tokio::test]
async fn setup_timeout_triggers_reconnect() {
    let (l, url) = listener().await;
    let mut c = cfg(&url);
    c.setup_timeout = Duration::from_millis(150);
    let mut h = spawn_live_translate(c);
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await; // never answer setup
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Reconnecting { attempt: 1 })).await;
    let (mut ws2, _) = accept(&l).await;
    next_json(&mut ws2).await;
    h.shutdown().await;
}

#[tokio::test]
async fn stalled_handshake_times_out() {
    let (l, url) = listener().await;
    let mut c = cfg(&url);
    c.io_timeout = Duration::from_millis(150);
    let mut h = spawn_live_translate(c);
    let (_tcp, _) = l.accept().await.unwrap(); // TCP open, never speaks WebSocket
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Reconnecting { attempt: 1 })).await;
    h.shutdown().await;
}

#[tokio::test]
async fn rejected_handle_is_dropped_not_auth() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    let (mut ws, _) = accept(&l).await;
    next_json(&mut ws).await;
    ws.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    ws.send(Message::Text(r#"{"sessionResumptionUpdate":{"newHandle":"h1","resumable":true}}"#.into()))
        .await
        .unwrap();
    wait_for(&mut h.events_rx, |e| matches!(e, LiveEvent::ResumptionHandle(_))).await;
    ws.close(None).await.unwrap();
    drop(ws);

    let (mut ws2, _) = accept(&l).await;
    let setup = next_json(&mut ws2).await;
    assert_eq!(setup["setup"]["sessionResumption"]["handle"], "h1");
    ws2.close(Some(CloseFrame { code: CloseCode::Policy, reason: "invalid session handle".into() }))
        .await
        .unwrap();
    drop(ws2);

    let (mut ws3, _) = accept(&l).await;
    let setup = next_json(&mut ws3).await;
    assert!(setup["setup"]["sessionResumption"].get("handle").is_none(), "stale handle reused: {setup}");
    ws3.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Connected)).await;
    h.shutdown().await;
}

#[tokio::test]
async fn backoff_grows_when_dropped_right_after_setup() {
    let (l, url) = listener().await;
    let mut h = spawn_live_translate(cfg(&url));
    for _ in 0..3 {
        let (mut ws, _) = accept(&l).await;
        next_json(&mut ws).await;
        ws.send(Message::Text(r#"{"setupComplete":{}}"#.into())).await.unwrap();
        ws.close(None).await.unwrap();
    }
    wait_for(&mut h.events_rx, |e| *e == LiveEvent::Connection(ConnState::Reconnecting { attempt: 3 })).await;
    h.shutdown().await;
}
