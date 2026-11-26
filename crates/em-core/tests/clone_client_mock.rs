use em_core::voice::client::CloneClient;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serve one HTTP request, answering with `status` and the given body chunks.
async fn serve_once(status: &'static str, chunks: Vec<Vec<u8>>) -> (String, tokio::task::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let n = s.read(&mut buf).await.unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let head = format!("HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
        s.write_all(head.as_bytes()).await.unwrap();
        for c in chunks {
            if s.write_all(format!("{:x}\r\n", c.len()).as_bytes()).await.is_err() {
                break;
            }
            let _ = s.write_all(&c).await;
            let _ = s.write_all(b"\r\n").await;
            let _ = s.flush().await;
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let _ = s.write_all(b"0\r\n\r\n").await;
        req
    });
    (url, h)
}

#[tokio::test]
async fn synthesize_streams_pcm_across_odd_chunks() {
    // samples 1, -2, 300 split at odd byte boundaries
    let (url, h) = serve_once("200 OK", vec![vec![1], vec![0, 254, 255, 44], vec![1]]).await;
    let c = CloneClient::new(url, "t0ken");
    let mut got = Vec::new();
    c.synthesize("こんにちは", "ja", |pcm| {
        got.extend(pcm);
        true
    })
    .await
    .unwrap();
    assert_eq!(got, vec![1, -2, 300]);
    let req = h.await.unwrap();
    assert!(req.starts_with("POST /tts "), "{req}");
    assert!(req.contains("\"lang\":\"ja\""), "{req}");
    assert!(req.to_lowercase().contains("authorization: bearer t0ken"), "{req}");
}

#[tokio::test]
async fn synthesize_stops_when_callback_false() {
    let (url, _h) = serve_once("200 OK", vec![vec![1, 0], vec![2, 0], vec![3, 0]]).await;
    let c = CloneClient::new(url, "t0ken");
    let mut calls = 0;
    c.synthesize("x", "en", |_| {
        calls += 1;
        false
    })
    .await
    .unwrap();
    assert_eq!(calls, 1);
}

#[tokio::test]
async fn health_false_on_error_status() {
    let (url, _h) = serve_once("503 Service Unavailable", vec![b"loading".to_vec()]).await;
    assert!(!CloneClient::new(url, "t0ken").health().await.unwrap());
}

#[tokio::test]
async fn synthesize_errors_on_http_error() {
    let (url, _h) = serve_once("500 Internal Server Error", vec![b"boom".to_vec()]).await;
    let r = CloneClient::new(url, "t0ken").synthesize("x", "en", |_| true).await;
    assert!(r.is_err());
}
