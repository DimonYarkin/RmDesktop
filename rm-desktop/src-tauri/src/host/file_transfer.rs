use crate::protocol::{FileChunkData, FileEndData, FileStartData, Message, MessageType};
use std::collections::HashMap;
use std::path::Path;
use tokio::fs;
use tokio::io::AsyncWriteExt;

pub struct FileReceiver {
    files: HashMap<String, ReceivedFile>,
}

struct ReceivedFile {
    path: String,
    received: u64,
}

impl FileReceiver {
    pub fn new() -> Self {
        FileReceiver {
            files: HashMap::new(),
        }
    }

    pub async fn handle_file_start(&mut self, data: &FileStartData) {
        let dir = std::env::temp_dir();

        let path = dir.join(&data.filename);

        self.files.insert(
            data.file_id.clone(),
            ReceivedFile {
                path: path.to_string_lossy().to_string(),
                received: 0,
            },
        );
    }

    pub async fn handle_file_chunk(&mut self, data: &FileChunkData) -> bool {
        if let Some(file) = self.files.get_mut(&data.file_id) {
            if let Ok(mut f) = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file.path)
                .await
            {
                let _ = f.write_all(&data.data).await;
                file.received += data.data.len() as u64;
                return true;
            }
        }
        false
    }

    pub fn handle_file_end(&mut self, data: &FileEndData) -> Option<String> {
        self.files.remove(&data.file_id).map(|f| f.path)
    }
}

pub struct FileSender;

impl FileSender {
    pub async fn send_file(
        path: &Path,
        tx: &tokio::sync::broadcast::Sender<Message>,
    ) -> Result<(), String> {
        let filename = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let metadata = fs::metadata(path)
            .await
            .map_err(|e| format!("Failed to read file: {}", e))?;
        let size = metadata.len();

        let file_id = format!(
            "{}_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
            rand::random::<u32>()
        );

        let start = FileStartData {
            file_id: file_id.clone(),
            filename,
            size,
        };
        let msg = Message::from_payload(MessageType::FileStart, &start);
        let _ = tx.send(msg);

        let mut file = fs::File::open(path)
            .await
            .map_err(|e| format!("Failed to open file: {}", e))?;

        let mut offset = 0u64;
        let chunk_size = 64 * 1024;
        let mut buf = vec![0u8; chunk_size];

        loop {
            let n = tokio::io::AsyncReadExt::read(&mut file, &mut buf)
                .await
                .map_err(|e| format!("Read error: {}", e))?;
            if n == 0 {
                break;
            }

            let chunk = FileChunkData {
                file_id: file_id.clone(),
                offset,
                data: buf[..n].to_vec(),
            };
            let msg = Message::from_payload(MessageType::FileChunk, &chunk);
            let _ = tx.send(msg);

            offset += n as u64;
        }

        let end = FileEndData {
            file_id: file_id.clone(),
        };
        let msg = Message::from_payload(MessageType::FileEnd, &end);
        let _ = tx.send(msg);

        Ok(())
    }
}
