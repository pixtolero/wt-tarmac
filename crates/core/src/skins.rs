use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use crate::game::is_game_root;

const MAX_SKIN_DEPTH: usize = 32;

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
        return Err("Choose a War Thunder installation folder first.".to_owned());
    }
    let root = skins_root(game_root);
    match fs::symlink_metadata(&root) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(
                    "The UserSkins folder must be a real directory, not a symlink.".to_owned(),
                );
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::create_dir(&root)
                .map_err(|error| format!("Could not create UserSkins: {error}"))?;
        }
        Err(error) => {
            return Err(format!("Could not read UserSkins: {error}"));
        }
    }
    Ok(root)
}

pub fn installed_skins(game_root: &Path) -> Result<Vec<InstalledSkin>, String> {
    let root = skins_root(game_root);
    let metadata = match fs::symlink_metadata(&root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Could not read UserSkins: {error}")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("The UserSkins folder must be a real directory, not a symlink.".to_owned());
    }

    let mut skins = Vec::new();
    collect_skins(&root, &root, 0, &mut skins)?;
    skins.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(skins)
}

fn collect_skins(
    root: &Path,
    directory: &Path,
    depth: usize,
    skins: &mut Vec<InstalledSkin>,
) -> Result<(), String> {
    if depth > MAX_SKIN_DEPTH {
        return Ok(());
    }
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("Could not read {}: {error}", directory.display()))?;
    let mut subdirectories = Vec::new();
    let mut has_blk = false;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Could not read {}: {error}", directory.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("Could not read {}: {error}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            subdirectories.push(path);
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("blk"))
        {
            has_blk = true;
        }
    }

    if directory != root && has_blk {
        let name = directory
            .strip_prefix(root)
            .map_err(|error| format!("Could not determine skin name: {error}"))?
            .to_string_lossy()
            .replace('\\', "/");
        skins.push(InstalledSkin {
            name,
            path: directory.to_path_buf(),
        });
        return Ok(());
    }

    for subdirectory in subdirectories {
        collect_skins(root, &subdirectory, depth + 1, skins)?;
    }
    Ok(())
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
    fn lists_direct_and_nested_skin_folders() {
        let temp = TempDir::new("list-skins");
        let game = game_directory(&temp);
        let skins = game.join("UserSkins");
        fs::create_dir_all(skins.join("Zeta")).unwrap();
        fs::write(skins.join("Zeta/skin.blk"), b"zeta").unwrap();
        fs::create_dir_all(skins.join("alpha")).unwrap();
        fs::write(skins.join("alpha/config.blk"), b"alpha").unwrap();
        fs::create_dir_all(skins.join("category/nested skin")).unwrap();
        fs::write(skins.join("category/nested skin/nested.blk"), b"nested").unwrap();
        fs::create_dir_all(skins.join("empty")).unwrap();
        fs::create_dir_all(skins.join(".hidden")).unwrap();
        fs::write(skins.join(".hidden/hidden.blk"), b"hidden").unwrap();
        fs::write(skins.join("not-a-skin"), b"file").unwrap();

        let installed = installed_skins(&game).unwrap();
        let names: Vec<String> = installed.iter().map(|skin| skin.name.clone()).collect();
        assert_eq!(names, vec!["alpha", "category/nested skin", "Zeta"]);
        let nested = installed
            .iter()
            .find(|skin| skin.name == "category/nested skin")
            .unwrap();
        assert_eq!(nested.path, skins.join("category/nested skin"));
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

    #[cfg(unix)]
    #[test]
    fn ignores_linked_skin_directories() {
        let temp = TempDir::new("linked-skin");
        let game = game_directory(&temp);
        let skins = game.join("UserSkins");
        fs::create_dir_all(&skins).unwrap();
        let actual = temp.path().join("actual-skin");
        fs::create_dir(&actual).unwrap();
        fs::write(actual.join("skin.blk"), b"skin").unwrap();
        std::os::unix::fs::symlink(&actual, skins.join("linked")).unwrap();

        assert!(installed_skins(&game).unwrap().is_empty());
    }
}
