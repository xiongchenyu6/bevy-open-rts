//! Keeps texts from one run of the game to the next: options, progress and saved matches.
//!
//! On the desktop they are files in the folder of the user, never in that of the game. In the
//! browser they are entries in the storage of the page.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use on_disk::{read, set_aside, write};
#[cfg(target_arch = "wasm32")]
pub(crate) use on_page::{read, set_aside, write};

#[cfg(not(target_arch = "wasm32"))]
mod on_disk {
    use std::path::{Path, PathBuf};

    fn folder() -> Result<PathBuf, String> {
        let from = |name| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        #[cfg(target_os = "windows")]
        let root = from("LOCALAPPDATA").or_else(|| from("APPDATA"));
        #[cfg(target_os = "macos")]
        let root = from("HOME").map(|home| home.join("Library/Application Support"));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let root = from("XDG_DATA_HOME")
            .filter(|path| path.is_absolute())
            .or_else(|| from("HOME").map(|home| home.join(".local/share")));
        root.filter(|path| path.is_absolute())
            .map(|root| root.join("bevy-open-rts"))
            .ok_or_else(|| "there is no folder to write to".to_string())
    }

    pub(crate) fn read(name: &str) -> Result<Option<String>, String> {
        read_in(&folder()?, name)
    }

    pub(crate) fn write(name: &str, text: &str) -> Result<(), String> {
        write_in(&folder()?, name, text)
    }

    /// Renames something that cannot be used, so that the next one does not destroy it.
    pub(crate) fn set_aside(name: &str) -> Result<(), String> {
        set_aside_in(&folder()?, name)
    }

    fn read_in(folder: &Path, name: &str) -> Result<Option<String>, String> {
        match std::fs::read(folder.join(format!("{name}.ron"))) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Writes next to the old file first, so that a crash leaves one of them whole.
    fn write_in(folder: &Path, name: &str, text: &str) -> Result<(), String> {
        let write = || {
            std::fs::create_dir_all(folder)?;
            let draft = folder.join(format!("{name}.{}.tmp", std::process::id()));
            std::fs::write(&draft, text)?;
            std::fs::rename(&draft, folder.join(format!("{name}.ron")))
        };
        write().map_err(|error| error.to_string())
    }

    fn set_aside_in(folder: &Path, name: &str) -> Result<(), String> {
        let free = (1..)
            .map(|number| folder.join(format!("{name}.damaged-{number}.ron")))
            .find(|path| !path.exists())
            .expect("there are enough numbers");
        std::fs::rename(folder.join(format!("{name}.ron")), free).map_err(|error| error.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        struct Folder(PathBuf);

        impl Folder {
            fn new() -> Self {
                Self(std::env::temp_dir().join(format!("open-rts-{}", uuid::Uuid::new_v4())))
            }
        }

        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn a_text_comes_back_and_a_missing_one_is_no_error() {
            let folder = Folder::new();
            assert_eq!(read_in(&folder.0, "game"), Ok(None));
            write_in(&folder.0, "game", "one").unwrap();
            write_in(&folder.0, "game", "two").unwrap();
            assert_eq!(read_in(&folder.0, "game"), Ok(Some("two".to_string())));
            assert_eq!(
                std::fs::read_dir(&folder.0).unwrap().count(),
                1,
                "no drafts are left"
            );
        }

        #[test]
        fn what_is_set_aside_is_kept_every_time() {
            let folder = Folder::new();
            for text in ["one", "two"] {
                write_in(&folder.0, "game", text).unwrap();
                set_aside_in(&folder.0, "game").unwrap();
            }
            assert_eq!(read_in(&folder.0, "game"), Ok(None));
            assert_eq!(
                read_in(&folder.0, "game.damaged-1"),
                Ok(Some("one".to_string()))
            );
            assert_eq!(
                read_in(&folder.0, "game.damaged-2"),
                Ok(Some("two".to_string()))
            );
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod on_page {
    fn storage() -> Result<web_sys::Storage, String> {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .ok_or_else(|| "the browser has no storage for this page".to_string())
    }

    fn key(name: &str) -> String {
        format!("open-rts-{name}")
    }

    pub(crate) fn read(name: &str) -> Result<Option<String>, String> {
        storage()?
            .get_item(&key(name))
            .map_err(|error| format!("{error:?}"))
    }

    pub(crate) fn write(name: &str, text: &str) -> Result<(), String> {
        storage()?
            .set_item(&key(name), text)
            .map_err(|error| format!("{error:?}"))
    }

    pub(crate) fn set_aside(name: &str) -> Result<(), String> {
        let text = read(name)?.unwrap_or_default();
        write(&format!("{name}-damaged"), &text)
    }
}
