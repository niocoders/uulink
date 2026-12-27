use crate::capture::list_monitors;
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};

fn map_button(name: &str) -> Button {
    match name {
        "right" => Button::Right,
        "middle" => Button::Middle,
        _ => Button::Left,
    }
}

fn map_key(key: &str) -> Option<Key> {
    match key {
        "Enter" => Some(Key::Return),
        "Backspace" => Some(Key::Backspace),
        "Tab" => Some(Key::Tab),
        "Escape" => Some(Key::Escape),
        " " | "Space" => Some(Key::Space),
        "Shift" => Some(Key::Shift),
        "Control" => Some(Key::Control),
        "Alt" => Some(Key::Alt),
        "Meta" => Some(Key::Meta),
        "ArrowUp" => Some(Key::UpArrow),
        "ArrowDown" => Some(Key::DownArrow),
        "ArrowLeft" => Some(Key::LeftArrow),
        "ArrowRight" => Some(Key::RightArrow),
        "Delete" => Some(Key::Delete),
        "Home" => Some(Key::Home),
        "End" => Some(Key::End),
        "PageUp" => Some(Key::PageUp),
        "PageDown" => Some(Key::PageDown),
        "CapsLock" => Some(Key::CapsLock),
        "F1" => Some(Key::F1),
        "F2" => Some(Key::F2),
        "F3" => Some(Key::F3),
        "F4" => Some(Key::F4),
        "F5" => Some(Key::F5),
        "F6" => Some(Key::F6),
        "F7" => Some(Key::F7),
        "F8" => Some(Key::F8),
        "F9" => Some(Key::F9),
        "F10" => Some(Key::F10),
        "F11" => Some(Key::F11),
        "F12" => Some(Key::F12),
        s if s.chars().count() == 1 => s.chars().next().map(Key::Unicode),
        _ => None,
    }
}

fn to_screen_xy(nx: f64, ny: f64, monitor_idx: usize) -> (i32, i32) {
    let monitors = list_monitors();
    if let Some(m) = monitors.get(monitor_idx).or_else(|| monitors.first()) {
        let px = m.x + ((nx.clamp(0.0, 1.0) * (m.width as f64)).round() as i32);
        let py = m.y + ((ny.clamp(0.0, 1.0) * (m.height as f64)).round() as i32);
        (px, py)
    } else {
        ((nx * 1920.0) as i32, (ny * 1080.0) as i32)
    }
}

pub fn handle_mouse_move(nx: f64, ny: f64, monitor_idx: usize) {
    let (x, y) = to_screen_xy(nx, ny, monitor_idx);
    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        let _ = enigo.move_mouse(x, y, Coordinate::Abs);
    }
}

pub fn handle_mouse_button(nx: f64, ny: f64, monitor_idx: usize, button: &str, down: bool) {
    let (x, y) = to_screen_xy(nx, ny, monitor_idx);
    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        let _ = enigo.move_mouse(x, y, Coordinate::Abs);
        let dir = if down {
            Direction::Press
        } else {
            Direction::Release
        };
        let _ = enigo.button(map_button(button), dir);
    }
}

pub fn handle_mouse_wheel(dx: i32, dy: i32) {
    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        if dy != 0 {
            let steps = (dy / 40).clamp(-10, 10);
            if steps != 0 {
                let _ = enigo.scroll(steps, Axis::Vertical);
            }
        }
        if dx != 0 {
            let steps = (dx / 40).clamp(-10, 10);
            if steps != 0 {
                let _ = enigo.scroll(steps, Axis::Horizontal);
            }
        }
    }
}

pub fn handle_key(key: &str, down: bool) {
    if let Some(k) = map_key(key) {
        if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
            let dir = if down {
                Direction::Press
            } else {
                Direction::Release
            };
            let _ = enigo.key(k, dir);
        }
    }
}

pub fn handle_key_combo(keys: &[String]) {
    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        let mapped: Vec<Key> = keys.iter().filter_map(|k| map_key(k)).collect();
        for k in &mapped {
            let _ = enigo.key(*k, Direction::Press);
        }
        for k in mapped.iter().rev() {
            let _ = enigo.key(*k, Direction::Release);
        }
    }
}
