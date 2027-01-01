use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use crate::game::is_game_root;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledSkin {
    pub name: String,
    pub path: PathBuf,
}

pub fn skins_root(game_root: &Path) -> PathBuf {
    game_root.join("UserSkins")
}

pub fn ensure_skins_root(game_root: &Path) -> Result<PathBuf, String> {
    if !is_game_root(game_root) {
        return Err("Choisissez d’abord un dossier d’installation de War Thunder.".to_owned());
    }
    let root = skins_root(game_root);
    match fs::symlink_metadata(&root) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(
                    "Le dossier UserSkins doit être un dossier réel, pas un lien.".to_owned(),
                );
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::create_dir(&root)
                .map_err(|error| format!("Impossible de créer UserSkins : {error}"))?;
        }
        Err(error) => {
            return Err(format!("Impossible de lire UserSkins : {error}"));
        }
    }
    Ok(root)
}

pub fn installed_skins(game_root: &Path) -> Result<Vec<InstalledSkin>, String> {
    let root = skins_root(game_root);
    let metadata = match fs::symlink_metadata(&root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Impossible de lire UserSkins : {error}")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Le dossier UserSkins doit être un dossier réel, pas un lien.".to_owned());
    }

    let entries =
        fs::read_dir(&root).map_err(|error| format!("Impossible de lire UserSkins : {error}"))?;
    let mut skins = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("Impossible de lire UserSkins : {error}"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Impossible de lire un skin : {error}"))?;
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        skins.push(InstalledSkin {
            name,
            path: entry.path(),
        });
    }
    skins.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(skins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn game_directory(temp: &TempDir) -> PathBuf {
        let game = temp.path().join("War Thunder");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("aces.exe"), b"game").unwrap();
        game
    }

    #[test]
    fn creates_user_skins_for_a_valid_game() {
        let temp = TempDir::new("create-skins");
        let game = game_directory(&temp);

        assert_eq!(ensure_skins_root(&game).unwrap(), game.join("UserSkins"));
        assert!(game.join("UserSkins").is_dir());
    }

    #[test]
    fn lists_real_skin_folders_in_name_order() {
        let temp = TempDir::new("list-skins");
        let game = game_directory(&temp);
        let skins = game.join("UserSkins");
        fs::create_dir_all(skins.join("Zeta")).unwrap();
        fs::create_dir_all(skins.join("alpha")).unwrap();
        fs::create_dir_all(skins.join(".hidden")).unwrap();
        fs::write(skins.join("not-a-skin"), b"file").unwrap();

        let names: Vec<String> = installed_skins(&game)
            .unwrap()
            .into_iter()
            .map(|skin| skin.name)
            .collect();
        assert_eq!(names, vec!["alpha", "Zeta"]);
    }

    #[test]
    fn refuses_to_create_user_skins_outside_a_game() {
        let temp = TempDir::new("invalid-game");

        assert!(ensure_skins_root(temp.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_linked_user_skins_directory() {
        let temp = TempDir::new("linked-skins");
        let game = game_directory(&temp);
        let actual = temp.path().join("actual");
        fs::create_dir(&actual).unwrap();
        std::os::unix::fs::symlink(&actual, game.join("UserSkins")).unwrap();

        assert!(ensure_skins_root(&game).is_err());
        assert!(installed_skins(&game).is_err());
    }
}
