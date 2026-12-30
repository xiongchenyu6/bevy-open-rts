//! The two languages of the interface, and what things are called.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Language {
    Zh,
    En,
}

/// The language that [`t`] speaks. A global, because texts are put together everywhere.
#[cfg(not(test))]
fn with_current_language<R>(look: impl FnOnce(&AtomicU8) -> R) -> R {
    static CURRENT_LANGUAGE: AtomicU8 = AtomicU8::new(1);
    look(&CURRENT_LANGUAGE)
}

/// Tests run side by side, and each has its own.
#[cfg(test)]
fn with_current_language<R>(look: impl FnOnce(&AtomicU8) -> R) -> R {
    thread_local!(static CURRENT_LANGUAGE: AtomicU8 = const { AtomicU8::new(1) });
    CURRENT_LANGUAGE.with(look)
}

/// Holds the signs that the game uses. Run `scripts/subset_font.sh` after new Chinese words.
pub(crate) const UI_FONT_PATH: &str = "fonts/wqy-microhei-ui.ttf";

pub(crate) fn set_current_language(language: Language) {
    let value = match language {
        Language::Zh => 0,
        Language::En => 1,
    };
    with_current_language(|language| language.store(value, Ordering::Relaxed));
}

pub(crate) fn current_language() -> Language {
    match with_current_language(|language| language.load(Ordering::Relaxed)) {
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

/// What is said, and about whom: "Ready: Tank".
pub(crate) fn about(what: &str, whom: &str) -> String {
    match current_language() {
        Language::Zh => format!("{what}：{whom}"),
        Language::En => format!("{what}: {whom}"),
    }
}

/// Something with a remark in brackets.
pub(crate) fn with_remark(what: &str, remark: &str) -> String {
    match current_language() {
        Language::Zh => format!("{what}（{remark}）"),
        Language::En => format!("{what} ({remark})"),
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

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, fs, path::Path};

    use super::*;
    use crate::ui::{NAMES_FONT_PATH, signs_in};

    fn is_chinese(sign: char) -> bool {
        ('\u{3400}'..='\u{9fff}').contains(&sign)
    }

    /// The lines of all files in which players find texts.
    fn lines() -> Vec<(String, String)> {
        fn read(place: &Path, lines: &mut Vec<(String, String)>) {
            if place.is_dir() {
                for entry in fs::read_dir(place).unwrap() {
                    read(&entry.unwrap().path(), lines);
                }
                return;
            }
            let kind = place.extension().and_then(|kind| kind.to_str());
            // This file has only examples.
            let is_other = place != Path::new("src/language.rs");
            if !matches!(kind, Some("rs" | "js" | "html")) || !is_other {
                return;
            }
            for (i, line) in fs::read_to_string(place).unwrap().lines().enumerate() {
                let line = line.to_string();
                lines.push((format!("{}:{}", place.display(), i + 1), line));
            }
        }
        let mut lines = Vec::new();
        for place in [
            "src",
            "web/index.html",
            "web/pwa.js",
            "web/game-cache.js",
            "web/downloads.js",
        ] {
            read(Path::new(place), &mut lines);
        }
        assert!(lines.len() > 10_000, "{}", lines.len());
        lines
    }

    /// Whether a sign that belongs to English stands at a Chinese word, with or without a gap.
    fn has_narrow_punctuation(line: &str) -> bool {
        let signs = line.chars().filter(|sign| *sign != ' ').collect::<Vec<_>>();
        signs.windows(2).any(|pair| {
            let is_narrow = |sign: char| ",:;?!()".contains(sign);
            (is_chinese(pair[0]) && is_narrow(pair[1]))
                || (is_narrow(pair[0]) && is_chinese(pair[1]))
        })
    }

    #[test]
    fn chinese_texts_have_chinese_punctuation() {
        for (text, is_wrong) in [
            ("采矿, 建造", true),
            ("建造 (矿)", true),
            ("采矿，建造。", false),
            ("t(\"采矿\", \"Mine\")", false),
        ] {
            assert_eq!(has_narrow_punctuation(text), is_wrong, "{text}");
        }
        let wrong = lines()
            .into_iter()
            .filter(|(_, line)| has_narrow_punctuation(line))
            .map(|(place, line)| format!("{place} {}", line.trim()))
            .collect::<Vec<_>>();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn signs_of(font: &str) -> HashSet<char> {
        signs_in(&fs::read(format!("assets/{font}")).unwrap())
    }

    #[test]
    fn players_can_have_names_in_other_letters() {
        let known = signs_of(NAMES_FONT_PATH);
        for name in ["张伟", "欧阳雪莹", "Иван", "Νίκος", "さくら"] {
            assert!(name.chars().all(|sign| known.contains(&sign)), "{name}");
        }
    }

    #[test]
    fn the_font_has_every_sign_of_the_game() {
        let known = signs_of(UI_FONT_PATH);
        assert!(known.contains(&'矿') && !known.contains(&'\u{9f98}'));
        let mut missing = lines()
            .into_iter()
            .filter(|(place, _)| place.starts_with("src"))
            .flat_map(|(_, line)| line.chars().collect::<Vec<_>>())
            .filter(|sign| is_chinese(*sign) && !known.contains(sign))
            .collect::<Vec<_>>();
        missing.sort_unstable();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "run scripts/subset_font.sh: {}",
            missing.into_iter().collect::<String>()
        );
    }
}
