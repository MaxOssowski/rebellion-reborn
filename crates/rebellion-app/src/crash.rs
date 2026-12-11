//! What the page shows when the game stops on a panic (`web/index.html`,
//! "crash screen").
//!
//! In the browser a panic aborts the WASM module: the picture freezes and
//! nothing says why. The hook here keeps the panic's message and lets the
//! page read it, with the build's commit, through exports. Exports, not
//! imports: a page that does not know them still loads the game.
//!
//! port: not part of the original (release review W2, 2026-12-05).

use std::cell::RefCell;

thread_local! {
    /// The first panic's message; later panics keep it. Per thread: the
    /// browser runs the game on one, and the hook runs on the panicking one.
    static MESSAGE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Keep `message` unless an earlier panic already left one.
fn record(message: &str) {
    MESSAGE.with(|kept| {
        if let Ok(mut kept) = kept.try_borrow_mut() {
            if kept.is_empty() {
                kept.push_str(message);
            }
        }
    });
}

/// The kept message, empty when the game has not panicked.
fn message() -> String {
    MESSAGE.with(|kept| {
        kept.try_borrow()
            .map(|kept| kept.clone())
            .unwrap_or_default()
    })
}

/// Keep each panic's message, then run the hook that was there before
/// (miniquad's, which writes it to the console).
pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record(&info.to_string());
        previous(info);
    }));
}

/// The build's commit (`scripts/build-wasm.sh` sets it), for the report.
pub fn build() -> &'static str {
    option_env!("OPEN_REBELLION_COMMIT").unwrap_or("unknown")
}

#[cfg(target_arch = "wasm32")]
mod exports {
    /// The page reads a text as its length here, then its bytes.
    static mut TEXT: Vec<u8> = Vec::new();

    fn hand_over(text: String) -> usize {
        // SAFETY: the browser runs the module on one thread, and the page
        // reads the bytes right after this call.
        unsafe {
            TEXT = text.into_bytes();
            (*std::ptr::addr_of!(TEXT)).len()
        }
    }

    /// The panic's message, by length; 0 when there was none.
    #[no_mangle]
    pub extern "C" fn open_rebellion_crash_message() -> usize {
        hand_over(super::message())
    }

    /// The build's commit, by length.
    #[no_mangle]
    pub extern "C" fn open_rebellion_build() -> usize {
        hand_over(super::build().to_string())
    }

    /// Where the last text handed over lies.
    #[no_mangle]
    pub extern "C" fn open_rebellion_text_ptr() -> *const u8 {
        // SAFETY: see `hand_over`.
        unsafe { (*std::ptr::addr_of!(TEXT)).as_ptr() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_leaves_its_message_and_place_for_the_page() {
        install();
        let outcome = std::panic::catch_unwind(|| panic!("the pack has no GDATA"));
        assert!(outcome.is_err());
        let kept = message();
        assert!(kept.contains("the pack has no GDATA"), "{kept}");
        assert!(kept.contains("crash.rs"), "{kept}");
        // A second panic does not hide the first.
        let _ = std::panic::catch_unwind(|| panic!("a later failure"));
        assert!(message().contains("the pack has no GDATA"));
        let _ = std::panic::take_hook();
    }
}
