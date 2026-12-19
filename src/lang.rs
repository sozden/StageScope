//! Interface language: English, or Turkish on request.

use std::sync::atomic::{AtomicBool, Ordering};

static TURKISH: AtomicBool = AtomicBool::new(false);

pub fn set_turkish(on: bool) {
    TURKISH.store(on, Ordering::Relaxed);
}

pub fn turkish() -> bool {
    TURKISH.load(Ordering::Relaxed)
}

/// The text in the current language.
pub fn t(en: &'static str, tr: &'static str) -> &'static str {
    if turkish() { tr } else { en }
}
