use crate::GameSave;
use std::path::{Path, PathBuf};

const SAVE_FILE: &str = "creature-pack-save.json";
const BACKUP_FILE: &str = "creature-pack-backup.json";

pub fn data_directory() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        std::env::var_os("EXTERNAL_STORAGE")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Android/data/com.creaturepack.game/files")
    }
    #[cfg(not(target_os = "android"))]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join(".creature-pack")
    }
}

pub fn save_path() -> PathBuf {
    data_directory().join(SAVE_FILE)
}

pub fn backup_path() -> PathBuf {
    data_directory().join(BACKUP_FILE)
}

pub fn load(path: &Path) -> Result<GameSave, String> {
    let contents = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let save: GameSave = serde_json::from_str(&contents).map_err(|error| error.to_string())?;
    if save.schema_version != 1 {
        return Err(format!("Unsupported save version {}.", save.schema_version));
    }
    Ok(save)
}

pub fn store(path: &Path, save: &GameSave) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let data = serde_json::to_vec_pretty(save).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, data).map_err(|error| error.to_string())?;
    std::fs::rename(temporary, path).map_err(|error| error.to_string())
}

pub fn load_or_default(path: &Path) -> Result<GameSave, String> {
    match load(path) {
        Ok(save) => Ok(save),
        Err(_error) if !path.exists() => Ok(GameSave::default()),
        Err(error) => Err(format!("Could not load save: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_round_trips_and_loads_default_when_absent() {
        let dir = std::env::temp_dir().join(format!("creature-pack-test-{}", std::process::id()));
        let path = dir.join("save.json");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load_or_default(&path).unwrap(), GameSave::default());
        let mut save = GameSave::default();
        save.coins = 1234;
        save.owned.insert("meadow-001".into(), 2);
        store(&path, &save).unwrap();
        assert_eq!(load(&path).unwrap(), save);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_save_is_reported_instead_of_reset() {
        let path =
            std::env::temp_dir().join(format!("creature-pack-corrupt-{}.json", std::process::id()));
        std::fs::write(&path, "not json").unwrap();
        assert!(load_or_default(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
