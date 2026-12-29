//! The two languages of the interface, and what things are called.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Language {
    Zh,
    En,
}

/// The language that [`t`] speaks. A global, because texts are put together everywhere.
static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(1);

/// Holds the signs that the game uses. Run `scripts/subset_font.sh` after new Chinese words.
pub(crate) const UI_FONT_PATH: &str = "fonts/wqy-microhei-ui.ttf";

pub(crate) fn set_current_language(language: Language) {
    let value = match language {
        Language::Zh => 0,
        Language::En => 1,
    };
    CURRENT_LANGUAGE.store(value, Ordering::Relaxed);
}

pub(crate) fn current_language() -> Language {
    match CURRENT_LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::En,
        _ => Language::Zh,
    }
}

/// Picks the Chinese or English variant of a UI string per the active language.
pub(crate) fn t(zh: &'static str, en: &'static str) -> &'static str {
    match current_language() {
        Language::Zh => zh,
        Language::En => en,
    }
}

pub(crate) fn signed_number(value: i32) -> String {
    if value > 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
}

/// The name of a thing as its faction calls it.
pub(crate) fn entity_name(id: &str, faction: Option<SkirmishFaction>) -> &'static str {
    registry::appearance(id, faction).map_or("?", |look| t(look.name_zh, look.name))
}

/// One sentence about what a thing is for.
pub(crate) fn entity_purpose(id: &str, faction: Option<SkirmishFaction>) -> &'static str {
    registry::appearance(id, faction).map_or("", |look| t(look.role_zh, look.role))
}
