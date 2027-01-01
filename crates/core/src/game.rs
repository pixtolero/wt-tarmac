use std::{
    env, fs,
    path::{Path, PathBuf},
};

const GAME_DIRECTORY: &str = "War Thunder";
const GAME_MARKERS: &[&str] = &["aces.exe", "win64/aces.exe", "launcher.exe", "config.blk"];

pub fn is_game_root(path: &Path) -> bool {
    path.is_dir()
        && GAME_MARKERS
            .iter()
            .any(|marker| path.join(marker).is_file())
}

pub fn validate_game_root(path: &Path) -> Result<PathBuf, String> {
    let root = path
        .canonicalize()
        .map_err(|error| format!("Impossible d’accéder au dossier sélectionné : {error}"))?;
    if !is_game_root(&root) {
        return Err("Ce dossier ne semble pas être une installation de War Thunder.".to_owned());
    }
    Ok(root)
}

pub fn detect_game() -> Option<PathBuf> {
    detect_game_in(&steam_library_folders())
}

pub fn detect_game_in(libraries: &[PathBuf]) -> Option<PathBuf> {
    libraries
        .iter()
        .map(|library| library.join("steamapps/common").join(GAME_DIRECTORY))
        .find(|path| is_game_root(path))
}

pub fn steam_library_folders() -> Vec<PathBuf> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let installations = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    let mut libraries = Vec::new();
    for installation in installations {
        if !installation.is_dir() {
            continue;
        }
        push_unique(&mut libraries, installation.clone());
        let library_file = installation.join("steamapps/libraryfolders.vdf");
        if let Ok(contents) = fs::read_to_string(library_file) {
            for library in parse_steam_library_folders(&contents) {
                push_unique(&mut libraries, library);
            }
        }
    }
    libraries
}

pub fn parse_steam_library_folders(contents: &str) -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for line in contents.lines() {
        let fields = quoted_fields(line);
        if fields.len() < 2 {
            continue;
        }
        let key = &fields[0];
        let is_path = key.eq_ignore_ascii_case("path");
        let is_legacy_index = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit());
        if (is_path || is_legacy_index) && !fields[1].is_empty() {
            let library = PathBuf::from(&fields[1]);
            if !libraries.contains(&library) {
                libraries.push(library);
            }
        }
    }
    libraries
}

fn push_unique(values: &mut Vec<PathBuf>, value: PathBuf) {
    if !values.contains(&value) {
        values.push(value);
    }
}

fn quoted_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character != '"' {
            continue;
        }
        let mut value = String::new();
        let mut escaped = false;
        let mut closed = false;
        for character in characters.by_ref() {
            if escaped {
                value.push(character);
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                closed = true;
                break;
            } else {
                value.push(character);
            }
        }
        if closed {
            fields.push(value);
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn parses_modern_and_legacy_steam_library_entries() {
        let contents = r#"
            "LibraryFolders"
            {
                "0"
                {
                    "path"      "/home/alice/.local/share/Steam"
                }
                "1"     "/mnt/games/SteamLibrary"
            }
        "#;

        assert_eq!(
            parse_steam_library_folders(contents),
            vec![
                PathBuf::from("/home/alice/.local/share/Steam"),
                PathBuf::from("/mnt/games/SteamLibrary"),
            ]
        );
    }

    #[test]
    fn detects_a_game_in_a_steam_library() {
        let temp = TempDir::new("detect");
        let game = temp.path().join("library/steamapps/common/War Thunder");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("aces.exe"), b"game").unwrap();

        assert_eq!(detect_game_in(&[temp.path().join("library")]), Some(game));
    }

    #[test]
    fn rejects_a_folder_without_game_files() {
        let temp = TempDir::new("invalid");
        let game = temp.path().join("War Thunder");
        fs::create_dir_all(&game).unwrap();

        assert!(!is_game_root(&game));
        assert!(validate_game_root(&game).is_err());
    }
}
