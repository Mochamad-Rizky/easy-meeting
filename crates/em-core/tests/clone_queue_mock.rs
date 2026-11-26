use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;
use std::time::Duration;

use em_core::voice::client::CloneClient;
use em_core::voice::queue::CloneQueue;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

/// Each request N answers with `chunks` chunks of the sample value N, `delay` apart.
async fn server(chunks: usize, delay: Duration) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let n = Arc::new(AtomicU16::new(0));
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let id = n.fetch_add(1, Ordering::SeqCst) as i16 + 1;
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let _ = s.read(&mut buf).await;
                let _ =
                    s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n").await;
                for _ in 0..chunks {
                    let body = id.to_le_bytes();
                    if s.write_all(b"2\r\n").await.is_err() {
                        return;
                    }
                    let _ = s.write_all(&body).await;
                    let _ = s.write_all(b"\r\n").await;
                    let _ = s.flush().await;
                    tokio::time::sleep(delay).await;
                }
                let _ = s.write_all(b"0\r\n\r\n").await;
            });
        }
    });
    url
}

async fn drain(rx: &mut mpsc::UnboundedReceiver<Vec<i16>>, wait: Duration) -> Vec<i16> {
    let mut all = Vec::new();
    while let Ok(Some(c)) = tokio::time::timeout(wait, rx.recv()).await {
        all.extend(c);
    }
    all
}

#[tokio::test]
async fn speaks_in_order() {
    let url = server(2, Duration::from_millis(5)).await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = CloneQueue::spawn(CloneClient::new(url, "t0ken"), "ja".into(), tx);
    q.say("一。".into());
    q.say("二。".into());
    assert_eq!(drain(&mut rx, Duration::from_millis(300)).await, vec![1, 1, 2, 2]);
}

#[tokio::test]
async fn cancel_drops_queue_and_current() {
    let url = server(20, Duration::from_millis(30)).await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = CloneQueue::spawn(CloneClient::new(url, "t0ken"), "ja".into(), tx);
    q.say("一。".into());
    q.say("二。".into());
    let first = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap().unwrap();
    assert_eq!(first, vec![1]);
    q.cancel();
    let rest = drain(&mut rx, Duration::from_millis(300)).await;
    assert!(rest.len() <= 1, "kept playing after cancel: {rest:?}");
    assert!(!rest.contains(&2), "queued sentence spoken after cancel");
    // the queue still works afterwards ("二" was never requested, so this is request #2)
    q.say("三。".into());
    let after = drain(&mut rx, Duration::from_millis(1500)).await;
    assert!(!after.is_empty() && after.iter().all(|&v| v == 2), "{after:?}");
}
