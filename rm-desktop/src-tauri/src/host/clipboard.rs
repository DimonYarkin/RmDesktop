use arboard::Clipboard;
use crate::protocol::{ClipboardData, Message, MessageType};
use std::sync::Arc;
use tokio::sync::broadcast;

pub struct ClipboardSync {
    last_content: Arc<tokio::sync::Mutex<String>>,
}

impl ClipboardSync {
    pub fn new() -> Self {
        ClipboardSync {
            last_content: Arc::new(tokio::sync::Mutex::new(String::new())),
        }
    }

    pub fn read_clipboard(&self) -> Option<String> {
        let mut clipboard = Clipboard::new().ok()?;
        clipboard.get_text().ok().map(|s| s.to_string())
    }

    pub async fn run_clipboard_loop(
        &self,
        tx: broadcast::Sender<Message>,
        mut shutdown: broadcast::Receiver<()>,
    ) {
        loop {
            tokio::select! {
                _ = shutdown.recv() => break,
                _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {}
            }

            if let Some(text) = self.read_clipboard() {
                let mut last = self.last_content.lock().await;
                if text != *last && !text.is_empty() {
                    *last = text.clone();
                    let data = ClipboardData { text };
                    let msg = Message::from_payload(MessageType::ClipboardSync, &data);
                    let _ = tx.send(msg);
                }
            }
        }
    }
}
