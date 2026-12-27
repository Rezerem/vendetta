//! The game's window: full screen, or as big as the screen allows.

use macroquad::prelude::set_fullscreen;
use std::cell::Cell;

/// The frames left to find the window and have it cover the screen: it may not be there at
/// once, nor be out of full screen yet.
const TRIES: u32 = 120;

thread_local! {
    static MAXIMISE: Cell<u32> = const { Cell::new(0) };
}

pub fn set(fullscreen: bool) {
    set_fullscreen(fullscreen);
    MAXIMISE.set(if fullscreen { 0 } else { TRIES });
}

/// The window as it opens (it is not in full screen).
pub fn open(fullscreen: bool) {
    if fullscreen {
        set(true);
    } else {
        MAXIMISE.set(TRIES);
    }
}

/// Every frame.
pub fn update() {
    let left = MAXIMISE.get();
    if left == 0 {
        return;
    }
    // (a few frames for full screen to end)
    let done = left < TRIES - 3 && maximise();
    MAXIMISE.set(if done { 0 } else { left - 1 });
}

/// Asks the system to; whether it could be asked.
#[cfg(windows)]
fn maximise() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> *mut std::ffi::c_void;
        fn PostMessageW(window: *mut std::ffi::c_void, message: u32, w: usize, l: isize) -> i32;
    }
    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MAXIMIZE: usize = 0xF030;
    // SAFETY: the window of this thread, if any. The message is posted, not sent: the window
    // hears of it between two frames, as of the player's own clicks.
    unsafe {
        let window = GetActiveWindow();
        !window.is_null() && PostMessageW(window, WM_SYSCOMMAND, SC_MAXIMIZE, 0) != 0
    }
}

#[cfg(not(windows))]
fn maximise() -> bool {
    true
}
