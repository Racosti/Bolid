//! Tiny two-language helper. The UI picks the language (auto-detected from
//! Windows, can be switched by the user) and every check text is written in
//! both Polish and English right where it is used.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// "pl" for Polish systems, "en" for everything else.
pub fn system_language() -> &'static str {
    match sys_locale::get_locale() {
        Some(l) if l.to_lowercase().starts_with("pl") => "pl",
        _ => "en",
    }
}

pub fn set_language(lang: &str) {
    ENGLISH.store(lang != "pl", Ordering::Relaxed);
}

pub fn is_en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Pick the Polish or English text.
pub fn t(pl: impl Into<String>, en: impl Into<String>) -> String {
    if is_en() {
        en.into()
    } else {
        pl.into()
    }
}
