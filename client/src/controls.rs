//! Whose hands the interface reads. Alone, the player has the keyboard and the mouse; with two
//! players on one computer (the original's "Mode 2 joueurs"), the first one has the keyboard,
//! whose numeric pad moves a cursor of its own and clicks (`ClsPerClavier.Positions/Clique`,
//! spec/05-render-ui.md §6.1), and the second one the mouse. The interface reads both through
//! these functions, named after macroquad's, once [`select`] has told whose turn it is.

use macroquad::input as mq;
use macroquad::input::{KeyCode, MouseButton};
use macroquad::time::{get_frame_time, get_time};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
pub enum Device {
    Both,
    Keyboard,
    Mouse,
}

/// The numeric pad's cursor: its speed at first, what it gains, at most (CSS pixels a second,
/// the gain a second too: 7.5 a poll, at some 30 polls a second).
const SPEED: (f32, f32, f32) = (40.0, 225.0, 450.0);
/// Seconds between two notches of the numeric pad's wheel.
const NOTCH: f64 = 0.2;

#[derive(Clone, Copy)]
struct Pad {
    /// In physical pixels, in its player's half of the screen; none before its first frame.
    pos: Option<(f32, f32)>,
    speed: f32,
    wheel: f32,
    next_notch: f64,
}

thread_local! {
    /// A menu over the game has the mouse and the keyboard.
    static BLOCKED: Cell<bool> = const { Cell::new(false) };
    static DEVICE: Cell<Device> = const { Cell::new(Device::Both) };
    static PAD: Cell<Pad> = const { Cell::new(Pad { pos: None, speed: SPEED.0, wheel: 0.0, next_notch: 0.0 }) };
}

/// Keeps the mouse and the keyboard from the interface, or gives them back.
#[cfg(not(target_arch = "wasm32"))]
pub fn block(blocked: bool) {
    BLOCKED.set(blocked);
}

/// From here on, the interface reads this device.
pub fn select(device: Device) {
    DEVICE.set(device);
}

fn device() -> Device {
    DEVICE.get()
}

/// The keys the numeric pad's cursor takes from the keyboard's player.
fn of_pad(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(key, Kp0 | Kp1 | Kp2 | Kp3 | Kp4 | Kp5 | Kp6 | Kp7 | Kp8 | Kp9 | KpDecimal | KpEnter)
}

fn reads(key: KeyCode) -> bool {
    if BLOCKED.get() {
        return false;
    }
    match device() {
        Device::Both => true,
        Device::Keyboard => !of_pad(key),
        Device::Mouse => false,
    }
}

pub fn is_key_down(key: KeyCode) -> bool {
    reads(key) && mq::is_key_down(key)
}

pub fn is_key_pressed(key: KeyCode) -> bool {
    reads(key) && mq::is_key_pressed(key)
}

/// The numeric pad's key for a mouse button.
fn pad_button(button: MouseButton) -> Option<KeyCode> {
    match button {
        MouseButton::Left => Some(KeyCode::Kp0),
        MouseButton::Right => Some(KeyCode::KpEnter),
        MouseButton::Middle => Some(KeyCode::KpDecimal),
        MouseButton::Unknown => None,
    }
}

pub fn is_mouse_button_down(button: MouseButton) -> bool {
    if BLOCKED.get() {
        return false;
    }
    if device() == Device::Keyboard { pad_button(button).is_some_and(mq::is_key_down) } else { mq::is_mouse_button_down(button) }
}

pub fn is_mouse_button_pressed(button: MouseButton) -> bool {
    if BLOCKED.get() {
        return false;
    }
    if device() == Device::Keyboard { pad_button(button).is_some_and(mq::is_key_pressed) } else { mq::is_mouse_button_pressed(button) }
}

pub fn is_mouse_button_released(button: MouseButton) -> bool {
    if BLOCKED.get() {
        return false;
    }
    if device() == Device::Keyboard { pad_button(button).is_some_and(mq::is_key_released) } else { mq::is_mouse_button_released(button) }
}

pub fn mouse_wheel() -> (f32, f32) {
    if BLOCKED.get() {
        return (0.0, 0.0);
    }
    if device() == Device::Keyboard { (0.0, PAD.get().wheel) } else { mq::mouse_wheel() }
}

/// Whether the cursor is off the game (see `storage::pointer_out`); the numeric pad's never is.
pub fn pointer_out() -> bool {
    BLOCKED.get() || (device() != Device::Keyboard && crate::storage::pointer_out())
}

/// Whether the browser may draw the cursor: it has only the mouse's.
pub fn browser_cursor() -> bool {
    device() != Device::Keyboard && crate::storage::browser_cursor()
}

/// Where the cursor is, in physical pixels from the left of its player's part of the screen,
/// which starts at `left` and is `size` big; `dpi`: physical pixels per CSS pixel. Called once
/// a frame: it moves the numeric pad's cursor.
pub fn pointer(left: f32, size: (f32, f32), dpi: f32) -> (f32, f32) {
    if device() != Device::Keyboard {
        let (x, y) = mq::mouse_position();
        let x = x * dpi - left;
        // (with two players, it stays in its half)
        return (if device() == Device::Mouse { x.clamp(0.0, size.0 - 1.0) } else { x }, y * dpi);
    }
    let mut pad = PAD.get();
    let on = |key| mq::is_key_down(key) as i32 as f32;
    let (dx, dy) = (on(KeyCode::Kp6) - on(KeyCode::Kp4), on(KeyCode::Kp2).max(on(KeyCode::Kp5)) - on(KeyCode::Kp8));
    let dt = get_frame_time().min(0.1);
    let (x, y) = pad.pos.unwrap_or((size.0 / 2.0, size.1 * 0.7));
    let step = pad.speed * dpi * dt;
    pad.pos = Some(((x + dx * step).clamp(0.0, size.0 - 1.0), (y + dy * step).clamp(0.0, size.1 - 1.0)));
    pad.speed = if (dx, dy) == (0.0, 0.0) { SPEED.0 } else { (pad.speed + SPEED.1 * dt).min(SPEED.2) };
    let turn = on(KeyCode::Kp9).max(on(KeyCode::Kp7)) - on(KeyCode::Kp3).max(on(KeyCode::Kp1));
    pad.wheel = 0.0;
    if turn == 0.0 {
        pad.next_notch = 0.0;
    } else if get_time() >= pad.next_notch {
        pad.wheel = turn;
        pad.next_notch = get_time() + NOTCH;
    }
    PAD.set(pad);
    pad.pos.unwrap()
}

/// The name a setting of the interface is kept under: the second player has its own.
pub fn key(name: &str) -> String {
    if device() == Device::Mouse { format!("{name}-2") } else { name.to_owned() }
}
