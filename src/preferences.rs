//! What the player has set in the options.

use crate::*;

const VERSION: u32 = 4;
const STORE: &str = "preferences";

#[derive(Resource, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preferences {
    pub(crate) fullscreen: bool,
    /// The battlefield gets fewer pixels when the computer is slow.
    pub(crate) dynamic_resolution: bool,
    pub(crate) language: Language,
    /// Loudness, 0..=1.
    pub(crate) master_volume: f32,
    pub(crate) music_volume: f32,
    pub(crate) sfx_volume: f32,
    pub(crate) voice_volume: f32,
    /// Radians away from looking straight down.
    pub(crate) camera_tilt: f32,
    /// Metres per second at the default distance.
    pub(crate) camera_pan_speed: f32,
    /// The view moves when the pointer touches the edge of the screen.
    pub(crate) camera_edge_pan: bool,
    /// Explosions shake the view.
    pub(crate) screen_shake: bool,
    /// Colours for people who cannot tell red from green.
    pub(crate) clear_colors: bool,
    /// Size of the interface, 1 is normal.
    pub(crate) interface_scale: f32,
    /// The next battle explains the first steps.
    pub(crate) first_steps: bool,
}

pub(crate) const INTERFACE_SCALE_MIN: f32 = 0.8;
pub(crate) const INTERFACE_SCALE_MAX: f32 = 1.4;

impl Default for Preferences {
    fn default() -> Self {
        Self {
            fullscreen: false,
            dynamic_resolution: true,
            language: Language::En,
            master_volume: 1.0,
            music_volume: 0.7,
            sfx_volume: 1.0,
            voice_volume: 1.0,
            camera_tilt: CAMERA_DEFAULT_TILT,
            camera_pan_speed: CAMERA_DEFAULT_PAN_SPEED,
            camera_edge_pan: true,
            screen_shake: true,
            clear_colors: false,
            interface_scale: 1.0,
            first_steps: true,
        }
    }
}

impl Preferences {
    fn is_valid(&self) -> bool {
        let volumes = [
            self.master_volume,
            self.music_volume,
            self.sfx_volume,
            self.voice_volume,
        ];
        volumes.iter().all(|volume| (0.0..=1.0).contains(volume))
            && (CAMERA_TILT_MIN..=CAMERA_TILT_MAX).contains(&self.camera_tilt)
            && (CAMERA_PAN_SPEED_MIN..=CAMERA_PAN_SPEED_MAX).contains(&self.camera_pan_speed)
            && (INTERFACE_SCALE_MIN..=INTERFACE_SCALE_MAX).contains(&self.interface_scale)
    }
}

fn encode(preferences: &Preferences) -> Result<String, String> {
    ron::ser::to_string(&(VERSION, preferences)).map_err(|error| error.to_string())
}

fn decode(text: &str) -> Result<Preferences, String> {
    let (version, preferences) =
        ron::from_str::<(u32, Preferences)>(text).map_err(|error| error.to_string())?;
    if version != VERSION || !preferences.is_valid() {
        return Err("not valid in this version".into());
    }
    Ok(preferences)
}

pub(crate) fn restore_preferences(storage: Res<Storage>, mut preferences: ResMut<Preferences>) {
    let text = storage.read(STORE);
    match text.and_then(|text| text.map(|text| decode(&text)).transpose()) {
        Ok(Some(saved)) => *preferences = saved,
        Ok(None) => {}
        Err(error) => warn!("The saved options cannot be used: {error}"),
    }
}

/// Language and window follow the options. The other ones are read where they matter.
pub(crate) fn apply_preferences(
    preferences: Res<Preferences>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !preferences.is_changed() {
        return;
    }
    set_current_language(preferences.language);
    set_clear_colors(preferences.clear_colors);
    if let Ok(mut window) = windows.single_mut()
        && (window.mode != WindowMode::Windowed) != preferences.fullscreen
    {
        window.mode = if preferences.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
    }
}

pub(crate) fn keep_preferences(
    preferences: Res<Preferences>,
    mut storage: ResMut<Storage>,
    mut saved: Local<Option<Preferences>>,
) {
    if saved.is_some_and(|saved| saved != *preferences)
        && let Err(error) = encode(&preferences).and_then(|text| storage.write(STORE, &text))
    {
        warn!("The options cannot be saved: {error}");
    }
    *saved = Some(*preferences);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_come_back_as_they_were_saved() {
        let preferences = Preferences {
            music_volume: 0.0,
            language: Language::Zh,
            camera_edge_pan: false,
            ..default()
        };
        assert_eq!(decode(&encode(&preferences).unwrap()), Ok(preferences));
    }

    #[test]
    fn options_of_another_version_or_out_of_range_are_refused() {
        let text = encode(&Preferences::default()).unwrap();
        let old = text.replacen(&format!("({VERSION},"), "(1,", 1);
        assert_ne!(old, text);
        assert!(decode(&old).is_err());
        let loud = Preferences {
            voice_volume: 2.0,
            ..default()
        };
        assert!(decode(&encode(&loud).unwrap()).is_err());
    }
}
