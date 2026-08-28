mod protocol;
mod host;

use host::capture::ScreenCapture;
use host::clipboard::ClipboardSync;
use host::file_transfer::{FileReceiver, FileSender};
use host::input::InputHandler;
use protocol::{
    ClickAction, ClipboardData, FileChunkData, FileEndData, FileStartData, Handshake, KeyPressData,
    Message, MessageType, MouseClickData, MouseMoveData,
};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, Mutex};

struct AppState {
    host_running: Arc<Mutex<bool>>,
    client_running: Arc<Mutex<bool>>,
    host_tx: Arc<Mutex<Option<broadcast::Sender<Message>>>>,
    client_tx: Arc<Mutex<Option<broadcast::Sender<Message>>>>,
    frames: Arc<Mutex<Vec<u8>>>,
    frame_size: Arc<Mutex<Option<(u32, u32)>>>,
}

impl AppState {
    fn new() -> Self {
        AppState {
            host_running: Arc::new(Mutex::new(false)),
            client_running: Arc::new(Mutex::new(false)),
            host_tx: Arc::new(Mutex::new(None)),
            client_tx: Arc::new(Mutex::new(None)),
            frames: Arc::new(Mutex::new(Vec::new())),
            frame_size: Arc::new(Mutex::new(None)),
        }
    }
}

#[derive(serde::Serialize)]
struct AvailableIp {
    label: String,
    ip: String,
}

#[tauri::command]
fn get_available_ips() -> Vec<AvailableIp> {
    use std::process::Command;
    let mut ips = Vec::new();

    // Try tailscale CLI first
    if let Ok(output) = Command::new("tailscale").args(["ip", "-4"]).output() {
        let ts_ip = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !ts_ip.is_empty() && ts_ip.contains('.') {
            println!("[IP] Tailscale IP: {}", ts_ip);
            ips.push(AvailableIp {
                label: "Tailscale".into(),
                ip: ts_ip,
            });
        }
    }

    // Fallback: scan for 100.x.x.x on utun interfaces (Tailscale CGNAT range)
    if ips.is_empty() {
        if let Ok(output) = Command::new("ifconfig").output() {
            let out = String::from_utf8_lossy(&output.stdout);
            let mut on_utun = false;
            for line in out.lines() {
                if line.starts_with("utun") {
                    on_utun = true;
                } else if !line.starts_with(' ') || line.starts_with("   ") == false {
                    on_utun = false;
                }
                if on_utun && line.contains("inet 100.") {
                    if let Some(start) = line.find("inet 100.") {
                        let rest = &line[start + 5..];
                        if let Some(end) = rest.find(|c: char| c.is_whitespace()) {
                            let ip = rest[..end].to_string();
                            println!("[IP] Tailscale (ifconfig): {}", ip);
                            ips.push(AvailableIp {
                                label: "Tailscale".into(),
                                ip,
                            });
                            break;
                        }
                    }
                }
            }
        }
    }

    // External IP
    let services = [
        "https://api.ipify.org?format=json",
        "https://icanhazip.com",
        "https://ifconfig.me/ip",
    ];

    for url in &services {
        if let Ok(output) = Command::new("curl")
            .args(["-s", "--max-time", "5", url])
            .output()
        {
            let body = String::from_utf8_lossy(&output.stdout).to_string();
            let ip = if body.starts_with('{') {
                serde_json::from_str::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| v.get("ip").and_then(|ip| ip.as_str()).map(String::from))
                    .unwrap_or_default()
            } else {
                body.trim().to_string()
            };
            if ip.contains('.') && !ip.is_empty() {
                println!("[IP] External IP: {}", ip);
                ips.push(AvailableIp {
                    label: "External".into(),
                    ip,
                });
                break;
            }
        }
    }

    if ips.is_empty() {
        ips.push(AvailableIp {
            label: "Local".into(),
            ip: "127.0.0.1".into(),
        });
    }

    ips
}

#[tauri::command]
fn get_local_ip() -> String {
    let ips = get_available_ips();
    ips.last().map(|i| i.ip.clone()).unwrap_or_else(|| "127.0.0.1".into())
}

#[tauri::command]
fn generate_code() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| {
            let idx = rng.gen_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'a' + idx - 10) as char
            }
        })
        .collect()
}

#[tauri::command]
async fn start_host(
    app: AppHandle,
    state: State<'_, AppState>,
    port: u16,
    code: String,
) -> Result<String, String> {
    let mut running = state.host_running.lock().await;
    if *running {
        return Err("Host already running".to_string());
    }
    *running = true;
    drop(running);

    let addr = format!("0.0.0.0:{}", port);
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Failed to bind: {}", e))?;

    let (shutdown_tx, _) = broadcast::channel::<()>(1);
    let (main_tx, _) = broadcast::channel::<Message>(100);

    {
        let mut tx_guard = state.host_tx.lock().await;
        *tx_guard = Some(main_tx.clone());
    }

    let state_clone = Arc::new(AppState {
        host_running: state.host_running.clone(),
        client_running: state.client_running.clone(),
        host_tx: state.host_tx.clone(),
        client_tx: state.client_tx.clone(),
        frames: state.frames.clone(),
        frame_size: state.frame_size.clone(),
    });

    let code_clone = code.clone();
    let app_clone = app.clone();

    tokio::spawn(async move {
        let capture = ScreenCapture::new(24, 70);
        let input_handler = Arc::new(InputHandler::new());
        let clipboard = ClipboardSync::new();

        let capture_tx = main_tx.clone();
        let capture_shutdown = shutdown_tx.subscribe();
        let capture_handle = tokio::spawn(async move {
            capture.run_capture_loop(capture_tx, capture_shutdown).await;
        });

        let clipboard_tx = main_tx.clone();
        let clipboard_shutdown = shutdown_tx.subscribe();
        let clipboard_handle = tokio::spawn(async move {
            clipboard.run_clipboard_loop(clipboard_tx, clipboard_shutdown).await;
        });

        let mut shutdown_rx = shutdown_tx.subscribe();

        loop {
            tokio::select! {
                result = listener.accept() => {
                    match result {
                        Ok((stream, _)) => {
                            let app = app_clone.clone();
                            let main_tx = main_tx.clone();
                            let input_handler = input_handler.clone();
                            let code = code_clone.clone();

                            tokio::spawn(async move {
                                handle_host_connection(
                                    stream, app, main_tx, &code, input_handler,
                                ).await;
                            });
                        }
                        Err(_) => break,
                    }
                }
                _ = shutdown_rx.recv() => {
                    break;
                }
            }
        }

        capture_handle.abort();
        clipboard_handle.abort();

        let mut running = state_clone.host_running.lock().await;
        *running = false;
    });

    Ok(format!("Listening on {}:{}", get_local_ip(), port))
}

#[tauri::command]
async fn stop_host(state: State<'_, AppState>) -> Result<(), String> {
    let mut running = state.host_running.lock().await;
    if !*running {
        return Err("Host not running".to_string());
    }
    *running = false;
    Ok(())
}

async fn handle_host_connection(
    stream: tokio::net::TcpStream,
    app: AppHandle,
    tx: broadcast::Sender<Message>,
    expected_code: &str,
    input_handler: Arc<InputHandler>,
) {
    use tokio::io::AsyncWriteExt;

    let (mut reader, mut writer) = stream.into_split();

    // Read and validate handshake
    let handshake_result = {
        let msg = protocol::read_message(&mut reader).await;
        match msg {
            Ok(m) if m.msg_type == MessageType::Handshake => {
                let handshake: Handshake = serde_json::from_slice(&m.payload).unwrap();
                handshake.code == expected_code
            }
            _ => false,
        }
    };

    if !handshake_result {
        let _ = writer
            .write_all(&Message::new(MessageType::Disconnect, &[]).serialize())
            .await;
        return;
    }

    let ack = Message::new(MessageType::HandshakeAck, &[]);
    let _ = writer.write_all(&ack.serialize()).await;
    let _ = writer.flush().await;

    // Spawn message writer
    let write_handle = {
        let mut rx = tx.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(msg) => {
                        let data = msg.serialize();
                        if writer.write_all(&data).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        })
    };

    // Handle incoming messages
    let mut file_receiver = FileReceiver::new();
    let read_handle = {
        let app_clone = app.clone();
        tokio::spawn(async move {
            loop {
                match protocol::read_message(&mut reader).await {
                    Ok(msg) => match msg.msg_type {
                        MessageType::MouseMove => {
                            if let Ok(data) = serde_json::from_slice::<MouseMoveData>(&msg.payload) {
                                input_handler.handle_mouse_move(&data);
                            }
                        }
                        MessageType::MouseClick => {
                            if let Ok(data) = serde_json::from_slice::<MouseClickData>(&msg.payload) {
                                input_handler.handle_mouse_click(&data);
                            }
                        }
                        MessageType::KeyPress => {
                            if let Ok(data) = serde_json::from_slice::<KeyPressData>(&msg.payload) {
                                input_handler.handle_key_press(&data);
                            }
                        }
                        MessageType::ClipboardSync => {
                            if let Ok(data) = serde_json::from_slice::<ClipboardData>(&msg.payload) {
                                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                    let _ = clipboard.set_text(&data.text);
                                }
                                let _ = app_clone.emit("clipboard-update", &data.text);
                            }
                        }
                        MessageType::FileStart => {
                            if let Ok(data) = serde_json::from_slice::<FileStartData>(&msg.payload) {
                                file_receiver.handle_file_start(&data).await;
                                let _ = app_clone.emit("file-transfer-progress", serde_json::json!({
                                    "file_id": data.file_id,
                                    "filename": data.filename,
                                    "size": data.size,
                                    "received": 0,
                                }));
                            }
                        }
                        MessageType::FileChunk => {
                            if let Ok(data) = serde_json::from_slice::<FileChunkData>(&msg.payload) {
                                file_receiver.handle_file_chunk(&data).await;
                            }
                        }
                        MessageType::FileEnd => {
                            if let Ok(data) = serde_json::from_slice::<FileEndData>(&msg.payload) {
                                if let Some(path) = file_receiver.handle_file_end(&data) {
                                    let _ = app_clone.emit("file-transfer-complete", path);
                                }
                            }
                        }
                        MessageType::Disconnect => break,
                        _ => {}
                    },
                    Err(_) => break,
                }
            }
        })
    };

    let _ = tokio::join!(read_handle, write_handle);
}

#[tauri::command]
async fn connect_to_host(
    app: AppHandle,
    state: State<'_, AppState>,
    host: String,
    port: u16,
    code: String,
) -> Result<String, String> {
    let mut running = state.client_running.lock().await;
    if *running {
        return Err("Already connected".to_string());
    }
    *running = true;
    drop(running);

    let addr = format!("{}:{}", host, port);
    let mut stream = tokio::net::TcpStream::connect(&addr)
        .await
        .map_err(|e| format!("Connection failed: {}", e))?;

    use tokio::io::AsyncWriteExt;

    let handshake = Handshake {
        version: 1,
        code: code.clone(),
    };
    let msg = Message::from_payload(MessageType::Handshake, &handshake);
    stream
        .write_all(&msg.serialize())
        .await
        .map_err(|e| format!("Send handshake failed: {}", e))?;

    let ack = protocol::read_message(&mut stream)
        .await
        .map_err(|e| format!("Read ack failed: {}", e))?;
    if ack.msg_type != MessageType::HandshakeAck {
        return Err("Connection rejected".to_string());
    }

    let (main_tx, _) = broadcast::channel::<Message>(100);
    {
        let mut tx_guard = state.client_tx.lock().await;
        *tx_guard = Some(main_tx.clone());
    }

    let state_clone = Arc::new(AppState {
        host_running: state.host_running.clone(),
        client_running: state.client_running.clone(),
        host_tx: state.host_tx.clone(),
        client_tx: state.client_tx.clone(),
        frames: state.frames.clone(),
        frame_size: state.frame_size.clone(),
    });

    let app_clone = app.clone();

    tokio::spawn(async move {
        let (mut reader, mut writer) = stream.into_split();

        let mut file_receiver = FileReceiver::new();

        // Spawn message writer
        let write_handle = {
            let mut rx = main_tx.subscribe();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(msg) => {
                            let data = msg.serialize();
                            if writer.write_all(&data).await.is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
        };

        // Handle incoming messages
        let read_handle = {
            let app_read = app.clone();
            tokio::spawn(async move {
                loop {
                    match protocol::read_message(&mut reader).await {
                        Ok(msg) => match msg.msg_type {
                            MessageType::ScreenFrame => {
                                if let Ok(data) =
                                    serde_json::from_slice::<protocol::ScreenFrameData>(&msg.payload)
                                {
                                    let state = app_read.state::<AppState>();
                                    let mut frames = state.frames.lock().await;
                                    *frames = data.jpeg_data;
                                    let mut size = state.frame_size.lock().await;
                                    *size = Some((data.width, data.height));
                                    let _ = app_read.emit("screen-frame", ());
                                }
                            }
                            MessageType::ClipboardSync => {
                                if let Ok(data) =
                                    serde_json::from_slice::<ClipboardData>(&msg.payload)
                                {
                                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                        let _ = clipboard.set_text(&data.text);
                                    }
                                }
                            }
                            MessageType::FileStart => {
                                if let Ok(data) =
                                    serde_json::from_slice::<FileStartData>(&msg.payload)
                                {
                                    file_receiver.handle_file_start(&data).await;
                                    let _ = app_read.emit("file-transfer-progress", serde_json::json!({
                                        "file_id": data.file_id,
                                        "filename": data.filename,
                                        "size": data.size,
                                        "received": 0,
                                    }));
                                }
                            }
                            MessageType::FileChunk => {
                                if let Ok(data) =
                                    serde_json::from_slice::<FileChunkData>(&msg.payload)
                                {
                                    file_receiver.handle_file_chunk(&data).await;
                                }
                            }
                            MessageType::FileEnd => {
                                if let Ok(data) =
                                    serde_json::from_slice::<FileEndData>(&msg.payload)
                                {
                                    if let Some(path) = file_receiver.handle_file_end(&data) {
                                        let _ = app_read.emit("file-transfer-complete", path);
                                    }
                                }
                            }
                            MessageType::Disconnect => break,
                            _ => {}
                        },
                        Err(_) => break,
                    }
                }
            })
        };

        let _ = tokio::join!(read_handle, write_handle);

        let mut running = state_clone.client_running.lock().await;
        *running = false;
        let _ = app_clone.emit("disconnected", ());
    });

    Ok("Connected".to_string())
}

#[tauri::command]
async fn disconnect(state: State<'_, AppState>) -> Result<(), String> {
    let mut running = state.client_running.lock().await;
    *running = false;
    Ok(())
}

#[tauri::command]
async fn get_frame(state: State<'_, AppState>) -> Result<Vec<u8>, String> {
    let frames = state.frames.lock().await;
    Ok(frames.clone())
}

#[tauri::command]
async fn send_mouse_move(state: State<'_, AppState>, x: f64, y: f64) -> Result<(), String> {
    let tx = state.client_tx.lock().await;
    if let Some(sender) = tx.as_ref() {
        let data = MouseMoveData { x, y };
        let msg = Message::from_payload(MessageType::MouseMove, &data);
        let _ = sender.send(msg);
    }
    Ok(())
}

#[tauri::command]
async fn send_mouse_click(
    state: State<'_, AppState>,
    button: String,
    action: String,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let tx = state.client_tx.lock().await;
    if let Some(sender) = tx.as_ref() {
        let btn = match button.as_str() {
            "right" => protocol::MouseButton::Right,
            "middle" => protocol::MouseButton::Middle,
            _ => protocol::MouseButton::Left,
        };
        let act = match action.as_str() {
            "release" => ClickAction::Release,
            _ => ClickAction::Press,
        };
        let data = MouseClickData {
            button: btn,
            action: act,
            x,
            y,
        };
        let msg = Message::from_payload(MessageType::MouseClick, &data);
        let _ = sender.send(msg);
    }
    Ok(())
}

#[tauri::command]
async fn send_key_press(
    state: State<'_, AppState>,
    key: String,
    chars: Option<String>,
) -> Result<(), String> {
    let tx = state.client_tx.lock().await;
    if let Some(sender) = tx.as_ref() {
        let data = KeyPressData { key, chars };
        let msg = Message::from_payload(MessageType::KeyPress, &data);
        let _ = sender.send(msg);
    }
    Ok(())
}

#[tauri::command]
async fn send_clipboard(state: State<'_, AppState>, text: String) -> Result<(), String> {
    let tx = state.client_tx.lock().await;
    if let Some(sender) = tx.as_ref() {
        let data = ClipboardData { text };
        let msg = Message::from_payload(MessageType::ClipboardSync, &data);
        let _ = sender.send(msg);
    }
    Ok(())
}

#[tauri::command]
async fn send_file(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let tx_guard = state.client_tx.lock().await;
    if let Some(sender) = tx_guard.as_ref() {
        FileSender::send_file(std::path::Path::new(&path), sender).await
    } else {
        Err("Not connected".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_local_ip,
            get_available_ips,
            generate_code,
            start_host,
            stop_host,
            connect_to_host,
            disconnect,
            get_frame,
            send_mouse_move,
            send_mouse_click,
            send_key_press,
            send_clipboard,
            send_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
