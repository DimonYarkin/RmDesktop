use crate::protocol::{ClickAction, KeyPressData, MouseButton, MouseClickData, MouseMoveData};
use enigo::{Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};
use std::sync::mpsc;
use std::thread;

pub enum InputEvent {
    MouseMove(f64, f64),
    MouseClick(MouseButton, ClickAction, f64, f64),
    KeyPress(String, Option<String>),
}

pub struct InputHandler {
    sender: mpsc::Sender<InputEvent>,
}

impl InputHandler {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel::<InputEvent>();

        thread::spawn(move || {
            let settings = Settings::default();
            let mut enigo = Enigo::new(&settings).unwrap();

            while let Ok(event) = receiver.recv() {
                match event {
                    InputEvent::MouseMove(x, y) => {
                        let _ = enigo.move_mouse(x as i32, y as i32, Coordinate::Abs);
                    }
                    InputEvent::MouseClick(button, action, x, y) => {
                        let btn = match button {
                            MouseButton::Left => Button::Left,
                            MouseButton::Right => Button::Right,
                            MouseButton::Middle => Button::Middle,
                        };
                        let _ = enigo.move_mouse(x as i32, y as i32, Coordinate::Abs);
                        match action {
                            ClickAction::Press => {
                                let _ = enigo.button(btn, Direction::Press);
                            }
                            ClickAction::Release => {
                                let _ = enigo.button(btn, Direction::Release);
                            }
                        }
                    }
                    InputEvent::KeyPress(key, chars) => {
                        if let Some(text) = chars {
                            let _ = enigo.text(&text);
                        } else {
                            let enigo_key = match key.as_str() {
                                "Return" | "Enter" => Some(enigo::Key::Return),
                                "Backspace" => Some(enigo::Key::Backspace),
                                "Tab" => Some(enigo::Key::Tab),
                                "Escape" => Some(enigo::Key::Escape),
                                "Delete" => Some(enigo::Key::Delete),
                                "ArrowUp" => Some(enigo::Key::UpArrow),
                                "ArrowDown" => Some(enigo::Key::DownArrow),
                                "ArrowLeft" => Some(enigo::Key::LeftArrow),
                                "ArrowRight" => Some(enigo::Key::RightArrow),
                                "Home" => Some(enigo::Key::Home),
                                "End" => Some(enigo::Key::End),
                                "PageUp" => Some(enigo::Key::PageUp),
                                "PageDown" => Some(enigo::Key::PageDown),
                                "Space" => Some(enigo::Key::Space),
                                "F1" => Some(enigo::Key::F1),
                                "F2" => Some(enigo::Key::F2),
                                "F3" => Some(enigo::Key::F3),
                                "F4" => Some(enigo::Key::F4),
                                "F5" => Some(enigo::Key::F5),
                                "F6" => Some(enigo::Key::F6),
                                "F7" => Some(enigo::Key::F7),
                                "F8" => Some(enigo::Key::F8),
                                "F9" => Some(enigo::Key::F9),
                                "F10" => Some(enigo::Key::F10),
                                "F11" => Some(enigo::Key::F11),
                                "F12" => Some(enigo::Key::F12),
                                "Control" => Some(enigo::Key::Control),
                                "Shift" => Some(enigo::Key::Shift),
                                "Alt" => Some(enigo::Key::Alt),
                                "Meta" | "Super" | "Command" | "CommandLeft" => Some(enigo::Key::Meta),
                                _ => None,
                            };

                            if let Some(k) = enigo_key {
                                let _ = enigo.key(k, Direction::Press);
                                let _ = enigo.key(k, Direction::Release);
                            }
                        }
                    }
                }
            }
        });

        InputHandler { sender }
    }

    pub fn handle_mouse_move(&self, data: &MouseMoveData) {
        let _ = self.sender.send(InputEvent::MouseMove(data.x, data.y));
    }

    pub fn handle_mouse_click(&self, data: &MouseClickData) {
        let _ = self.sender.send(InputEvent::MouseClick(
            data.button.clone(),
            data.action.clone(),
            data.x,
            data.y,
        ));
    }

    pub fn handle_key_press(&self, data: &KeyPressData) {
        let _ = self.sender.send(InputEvent::KeyPress(
            data.key.clone(),
            data.chars.clone(),
        ));
    }
}
