use std::{
    env, fs,
    io::{self, ErrorKind, Write},
    path::Path,
};

use color_eyre::eyre::{Result, WrapErr};
use tempfile::NamedTempFile;

use crate::{
    bubble::Bubbles,
    config::{AppConfig, load_config},
    creature::{CreatureDef, load_creatures},
    world::{WorldLayer, load_world_layer},
};

const CONFIG_FILE: &str = "config.kdl";
const DEFAULT_KDLS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/default_kdls.rs"));

pub struct ReefData {
    pub config: AppConfig,
    pub definitions: Vec<CreatureDef>,
    pub surface: WorldLayer,
    pub floor: WorldLayer,
    pub bubbles: Option<Bubbles>,
}

impl ReefData {
    pub fn discover(config: Option<&Path>) -> Result<Self> {
        if let Some(path) = config {
            let metadata =
                fs::metadata(path).wrap_err_with(|| format!("opening {}", path.display()))?;
            return if metadata.is_dir() {
                Self::load(&path.join(CONFIG_FILE))
            } else {
                Self::load(path)
            };
        }

        let local_error = match Self::load(Path::new(CONFIG_FILE)) {
            Ok(data) => return Ok(data),
            Err(error)
                if error
                    .downcast_ref::<io::Error>()
                    .is_some_and(|source| source.kind() == ErrorKind::NotFound) =>
            {
                error
            }
            Err(error) => return Err(error),
        };
        let Some(home) = env::home_dir() else {
            return Err(local_error).wrap_err("could not determine the home directory");
        };
        let path = home.join(".config").join("reefs").join(CONFIG_FILE);
        Self::load(&path).wrap_err_with(|| {
            format!(
                "could not load reef data from the working directory ({local_error:#}) or {}",
                path.display()
            )
        })
    }

    fn load(path: &Path) -> Result<Self> {
        let config = load_config(path)?;
        let dir = path.parent().unwrap_or(Path::new(""));
        let definitions = load_creatures(&dir.join("art/creatures"))?;
        Self::from_config(config, definitions)
    }

    pub fn from_config(config: AppConfig, definitions: Vec<CreatureDef>) -> Result<Self> {
        let surface = load_world_layer(&config.reef.horizontal.surface)?;
        let floor = load_world_layer(&config.reef.horizontal.floor)?;
        let bubbles = config
            .reef
            .bubble_file
            .as_deref()
            .map(Bubbles::load)
            .transpose()?;
        Ok(Self {
            config,
            definitions,
            surface,
            floor,
            bubbles,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    New,
    Overwrite,
    Update,
}

pub fn write_defaults(dir: &Path, mode: WriteMode) -> Result<()> {
    if mode == WriteMode::New {
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)
                .wrap_err_with(|| format!("creating parent directory {}", parent.display()))?;
        }
        fs::create_dir(dir)
            .wrap_err_with(|| format!("creating new directory {}", dir.display()))?;
    } else {
        fs::create_dir_all(dir)
            .wrap_err_with(|| format!("creating directory {}", dir.display()))?;
    }

    for &(relative_path, contents) in DEFAULT_KDLS {
        let path = dir.join(relative_path);
        write_default(&path, contents, mode)
            .wrap_err_with(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

fn write_default(path: &Path, contents: &[u8], mode: WriteMode) -> io::Result<()> {
    if mode == WriteMode::Update {
        match fs::symlink_metadata(path) {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    let parent = path.parent().expect("bundled file has an output directory");
    fs::create_dir_all(parent)?;
    let mut file = NamedTempFile::new_in(parent)?;
    file.write_all(contents)?;
    let result = match mode {
        WriteMode::Overwrite => file.persist(path),
        WriteMode::New | WriteMode::Update => file.persist_noclobber(path),
    };
    match result {
        Ok(_) => Ok(()),
        Err(error)
            if mode == WriteMode::Update && error.error.kind() == ErrorKind::AlreadyExists =>
        {
            Ok(())
        }
        Err(error) => Err(error.error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_fills_missing_defaults_and_overwrite_preserves_other_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("reef");
        write_defaults(&dir, WriteMode::Update)?;

        let config_path = dir.join(CONFIG_FILE);
        let world_path = dir.join("art/world/floor1.kdl");
        let custom_path = dir.join("art/creatures/custom.kdl");
        let default_config = fs::read(&config_path)?;
        let default_world = fs::read(&world_path)?;
        fs::write(&config_path, "custom config")?;
        fs::write(&custom_path, "custom creature")?;
        fs::remove_file(&world_path)?;

        assert!(write_defaults(&dir, WriteMode::New).is_err());
        assert!(!world_path.try_exists()?);

        write_defaults(&dir, WriteMode::Update)?;
        assert_eq!(fs::read_to_string(&config_path)?, "custom config");
        assert_eq!(fs::read(&world_path)?, default_world);

        write_defaults(&dir, WriteMode::Overwrite)?;
        assert_eq!(fs::read(&config_path)?, default_config);
        assert_eq!(fs::read_to_string(&custom_path)?, "custom creature");
        Ok(())
    }

    #[test]
    fn loads_assets_next_to_an_alternate_config() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("reef");
        write_defaults(&dir, WriteMode::New)?;

        let default_path = dir.join(CONFIG_FILE);
        let alternate_path = dir.join("alternate.kdl");
        let defaults = ReefData::discover(Some(&dir))?;
        assert_eq!(
            ReefData::discover(Some(&default_path))?.definitions.len(),
            defaults.definitions.len()
        );

        fs::rename(&default_path, &alternate_path)?;
        let alternate = ReefData::discover(Some(&alternate_path))?;
        assert_eq!(alternate.definitions.len(), defaults.definitions.len());
        assert!(alternate.bubbles.is_some());
        assert_eq!(
            alternate.config.reef.horizontal.surface.file,
            dir.join("art/world/surface1.kdl")
        );
        Ok(())
    }
}
