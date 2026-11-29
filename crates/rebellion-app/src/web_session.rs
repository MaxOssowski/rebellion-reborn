//! The session check in the browser: with `?session-check=1` the page may
//! call `open_rebellion_session_check()`, which runs the same check as the
//! native developer command Check Session Replay (the session log's replay
//! against the game's state; `rebellion_data::session`) and hands its line
//! to the page (`window.__openRebellionSession`). Without the query the
//! call does nothing.
//!
//! port: the session log is the port's own tool.

use std::sync::atomic::{AtomicBool, Ordering};

static REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" {
    fn open_rebellion_session_check_enabled() -> u32;
    fn open_rebellion_session_emit(ptr: *const u8, len: usize);
}

/// The page asks for a session check (ignored without the query).
#[no_mangle]
pub extern "C" fn open_rebellion_session_check() {
    if unsafe { open_rebellion_session_check_enabled() } == 1 {
        REQUESTED.store(true, Ordering::Release);
    }
}

/// Whether a check was asked for since the last frame.
pub fn take_request() -> bool {
    REQUESTED.swap(false, Ordering::AcqRel)
}

/// Hand the check's line to the page.
pub fn emit(text: &str) {
    unsafe { open_rebellion_session_emit(text.as_ptr(), text.len()) };
}
