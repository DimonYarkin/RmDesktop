use serde::{Deserialize, Serialize};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageType {
    Handshake,
    HandshakeAck,
    ScreenFrame,
    MouseMove,
    MouseClick,
    KeyPress,
    ClipboardSync,
    FileStart,
    FileChunk,
    FileEnd,
    Disconnect,
}

impl MessageType {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(MessageType::Handshake),
            0x02 => Some(MessageType::HandshakeAck),
            0x03 => Some(MessageType::ScreenFrame),
            0x04 => Some(MessageType::MouseMove),
            0x05 => Some(MessageType::MouseClick),
            0x06 => Some(MessageType::KeyPress),
            0x07 => Some(MessageType::ClipboardSync),
            0x08 => Some(MessageType::FileStart),
            0x09 => Some(MessageType::FileChunk),
            0x0A => Some(MessageType::FileEnd),
            0xFF => Some(MessageType::Disconnect),
            _ => None,
        }
    }

    pub fn to_u8(&self) -> u8 {
        match self {
            MessageType::Handshake => 0x01,
            MessageType::HandshakeAck => 0x02,
            MessageType::ScreenFrame => 0x03,
            MessageType::MouseMove => 0x04,
            MessageType::MouseClick => 0x05,
            MessageType::KeyPress => 0x06,
            MessageType::ClipboardSync => 0x07,
            MessageType::FileStart => 0x08,
            MessageType::FileChunk => 0x09,
            MessageType::FileEnd => 0x0A,
            MessageType::Disconnect => 0xFF,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClickAction {
    Press,
    Release,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Handshake {
    pub version: u32,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenFrameData {
    pub width: u32,
    pub height: u32,
    pub jpeg_data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseMoveData {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseClickData {
    pub button: MouseButton,
    pub action: ClickAction,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyPressData {
    pub key: String,
    pub chars: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardData {
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileStartData {
    pub file_id: String,
    pub filename: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChunkData {
    pub file_id: String,
    pub offset: u64,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEndData {
    pub file_id: String,
}

#[derive(Clone)]
pub struct Message {
    pub msg_type: MessageType,
    pub payload: Vec<u8>,
}

impl Message {
    pub fn new(msg_type: MessageType, payload: &[u8]) -> Self {
        Message {
            msg_type,
            payload: payload.to_vec(),
        }
    }

    pub fn from_payload(msg_type: MessageType, data: &impl Serialize) -> Self {
        let payload = serde_json::to_vec(data).unwrap_or_default();
        Message::new(msg_type, &payload)
    }

    pub fn serialize(&self) -> Vec<u8> {
        let len = self.payload.len() as u32;
        let mut buf = Vec::with_capacity(5 + self.payload.len());
        buf.extend_from_slice(&len.to_be_bytes());
        buf.push(self.msg_type.to_u8());
        buf.extend_from_slice(&self.payload);
        buf
    }
}

pub async fn read_message<S: AsyncRead + Unpin>(stream: &mut S) -> io::Result<Message> {
    let len = stream.read_u32().await?;
    if len > 50 * 1024 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Message too large"));
    }
    let msg_type_byte = stream.read_u8().await?;
    let msg_type = MessageType::from_u8(msg_type_byte)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("Unknown message type: {:#x}", msg_type_byte)))?;
    let mut payload = vec![0u8; len as usize];
    stream.read_exact(&mut payload).await?;
    Ok(Message { msg_type, payload })
}
