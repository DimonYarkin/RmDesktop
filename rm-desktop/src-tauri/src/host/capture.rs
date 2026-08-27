use crate::protocol::{Message, MessageType, ScreenFrameData};
use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use std::io::Cursor;
use tokio::sync::broadcast;

pub struct ScreenCapture {
    fps: u32,
    quality: u8,
}

impl ScreenCapture {
    pub fn new(fps: u32, quality: u8) -> Self {
        ScreenCapture { fps, quality }
    }

    pub fn capture_frame(&self) -> Option<(Vec<u8>, u32, u32)> {
        let screens = screenshots::Screen::all().ok()?;
        let screen = screens.first()?;

        let rgba = screen.capture().ok()?;
        let width = rgba.width();
        let height = rgba.height();
        let raw = rgba.as_raw().to_vec();

        let img_buffer = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, raw)?;
        let dynamic = DynamicImage::ImageRgba8(img_buffer);

        let mut buf = Cursor::new(Vec::new());
        let encoder = JpegEncoder::new_with_quality(&mut buf, self.quality);
        dynamic.write_with_encoder(encoder).ok()?;
        let jpeg_data = buf.into_inner();

        Some((jpeg_data, width, height))
    }

    pub async fn run_capture_loop(
        &self,
        tx: broadcast::Sender<Message>,
        mut shutdown: broadcast::Receiver<()>,
    ) {
        let interval_ms = 1000 / self.fps;
        loop {
            tokio::select! {
                _ = shutdown.recv() => break,
                _ = tokio::time::sleep(std::time::Duration::from_millis(interval_ms as u64)) => {}
            }

            if let Some((jpeg_data, width, height)) = self.capture_frame() {
                let frame = ScreenFrameData {
                    width,
                    height,
                    jpeg_data,
                };
                let msg = Message::from_payload(MessageType::ScreenFrame, &frame);
                let _ = tx.send(msg);
            }
        }
    }
}
