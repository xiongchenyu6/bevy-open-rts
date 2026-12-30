//! The name under which the others see this player.

use super::*;

const STORE: &str = "player-name";
/// So many letters have room in every list. A Chinese sign counts twice.
const WIDEST: usize = 16;

/// Names for those who type none, with a number behind them.
const CALL_SIGNS: [(&str, &str); 12] = [
    ("猎鹰", "Falcon"),
    ("铁砧", "Anvil"),
    ("彗星", "Comet"),
    ("灰獾", "Badger"),
    ("鹞鹰", "Harrier"),
    ("花岗岩", "Granite"),
    ("猞猁", "Lynx"),
    ("幻影", "Mirage"),
    ("游牧者", "Nomad"),
    ("渡鸦", "Raven"),
    ("军刀", "Sabre"),
    ("冻原", "Tundra"),
];

/// What can be used of a name: signs that the room service takes and that can be written, and not
/// too many of them.
pub(crate) fn fitted_name(typed: &str) -> String {
    let mut width = 0;
    typed
        .chars()
        .filter(|sign| sign.is_alphanumeric() || " -_.,'!?&+#*~·".contains(*sign))
        .take_while(|sign| {
            width += if sign.len_utf8() > 2 { 2 } else { 1 };
            width <= WIDEST
        })
        .collect()
}

impl OnlineSession {
    /// The name of those who have typed none.
    pub(crate) fn call_sign(&self) -> String {
        let seed = self.session_key.bytes().fold(17u32, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(byte.into())
        });
        let (zh, en) = CALL_SIGNS[seed as usize / 90 % CALL_SIGNS.len()];
        format!("{} {}", t(zh, en), seed % 90 + 10)
    }

    /// The name that the others see.
    pub(crate) fn name(&self) -> String {
        let typed = fitted_name(&self.typed_name).trim().to_string();
        if typed.is_empty() {
            self.call_sign()
        } else {
            typed
        }
    }

    pub(super) fn player_name(&self) -> PlayerName {
        PlayerName::new(self.name()).expect("the name fits the rules of the service")
    }
}

pub(crate) fn restore_name(storage: Res<Storage>, mut session: ResMut<OnlineSession>) {
    let saved = storage.read(STORE).and_then(|text| {
        let name = text.map(|text| ron::from_str::<String>(&text));
        name.transpose().map_err(|error| error.to_string())
    });
    match saved {
        Ok(name) => session.typed_name = fitted_name(&name.unwrap_or_default()),
        Err(error) => warn!("The name of the player cannot be read: {error}"),
    }
}

/// Writes the name down as soon as it is another one.
pub(crate) fn keep_name(
    session: Res<OnlineSession>,
    mut storage: ResMut<Storage>,
    mut saved: Local<Option<String>>,
) {
    if saved.as_ref() == Some(&session.typed_name) {
        return;
    }
    if saved.is_some() {
        let written = ron::to_string(&session.typed_name).map_err(|error| error.to_string());
        if let Err(error) = written.and_then(|text| storage.write(STORE, &text)) {
            warn!("The name of the player cannot be saved: {error}");
        }
    }
    *saved = Some(session.typed_name.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_that_is_typed_is_one_that_the_service_takes() {
        for typed in [
            "",
            "   ",
            "Commander Keen of the 7th",
            "指挥官指挥官指挥官",
            "a/b\\c\u{7}",
            "\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}",
            "éééééééééééééééééééé",
        ] {
            let session = OnlineSession {
                typed_name: typed.into(),
                ..default()
            };
            let name = session.player_name();
            assert!(!name.as_str().trim().is_empty(), "{typed:?}");
        }
    }

    #[test]
    fn what_is_typed_is_what_the_others_see() {
        let mut session = OnlineSession {
            typed_name: " 小明 ".into(),
            ..default()
        };
        assert_eq!(session.name(), "小明");
        session.typed_name = " ".into();
        assert_eq!(session.name(), session.call_sign());
    }

    #[test]
    fn players_without_a_name_can_be_told_apart() {
        let names = (0..40).map(|_| OnlineSession::default().name());
        let names = names.collect::<HashSet<_>>();
        assert!(names.len() > 25, "{names:?}");
    }
}
