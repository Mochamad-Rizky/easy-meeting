//! Speaks sentences one at a time through the clone sidecar; cancellable.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::client::CloneClient;

#[derive(Clone)]
pub struct CloneQueue {
    tx: mpsc::UnboundedSender<(u64, String)>,
    /// Bumped by `cancel`; work tagged with an older epoch is dropped.
    epoch: Arc<AtomicU64>,
    lang: Arc<Mutex<String>>,
}

impl CloneQueue {
    /// Must be called inside a tokio runtime. Audio (PCM16 mono 24 kHz) goes to `out`.
    pub fn spawn(client: CloneClient, lang: String, out: mpsc::UnboundedSender<Vec<i16>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(u64, String)>();
        let epoch = Arc::new(AtomicU64::new(0));
        let lang = Arc::new(Mutex::new(lang));
        let (ep, lg) = (epoch.clone(), lang.clone());
        tokio::spawn(async move {
            while let Some((tag, sentence)) = rx.recv().await {
                if tag != ep.load(Ordering::SeqCst) {
                    continue;
                }
                let l = lg.lock().clone();
                let result = client
                    .synthesize(&sentence, &l, |pcm| {
                        ep.load(Ordering::SeqCst) == tag && out.send(pcm).is_ok()
                    })
                    .await;
                if let Err(e) = result {
                    tracing::warn!("clone tts failed: {e}");
                }
            }
        });
        Self { tx, epoch, lang }
    }

    pub fn say(&self, sentence: String) {
        let _ = self.tx.send((self.epoch.load(Ordering::SeqCst), sentence));
    }

    /// Drop queued sentences and stop the one being synthesized.
    pub fn cancel(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_lang(&self, lang: String) {
        *self.lang.lock() = lang;
    }
}
