use colored::Colorize;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub enum SetupResult {
    Anonymous,
    Connected(String),
    Invalid,
}

#[derive(Serialize, Deserialize)]
pub struct UserConfig {
    pub node_id: String,
    pub user_id: Option<String>,
}

/// The default predefined node id used when no configuration exists yet.
pub const DEFAULT_NODE_ID: &str = "NODE_ID_MU";

fn project_config_dir() -> PathBuf {
    let proj_dirs =
        ProjectDirs::from("xyz", "nexus", "cli").expect("Failed to determine config directory");
    proj_dirs.config_dir().to_path_buf()
}

/// Persist the given node id as a `user.json` file inside `config_dir`.
///
/// The directory is created if it does not exist. This is the testable core of
/// [`save_node_id`] with the target directory injected instead of resolved from
/// [`ProjectDirs`].
pub fn save_node_id_at(config_dir: &Path, node_id: &str) -> std::io::Result<()> {
    let config_path = config_dir.join("user.json");

    let config = UserConfig {
        node_id: node_id.to_string(),
        user_id: None,
    };

    fs::create_dir_all(config_dir)?;
    fs::write(&config_path, serde_json::to_string_pretty(&config)?)?;

    Ok(())
}

/// Run the setup flow against an explicit `config_dir`.
///
/// This is the pure, synchronous, testable core of [`run_initial_setup`]. If a
/// valid `user.json` already exists it is reused; a corrupt file yields
/// [`SetupResult::Invalid`]; otherwise the predefined node id is saved.
pub fn run_setup_at(config_dir: &Path) -> SetupResult {
    let config_path = config_dir.join("user.json");

    if config_path.exists() {
        match fs::read_to_string(&config_path) {
            Ok(content) => match serde_json::from_str::<UserConfig>(&content) {
                Ok(user_config) => {
                    return SetupResult::Connected(user_config.node_id);
                }
                Err(e) => {
                    println!("{}", format!("Failed to parse config file: {}", e).red());
                    return SetupResult::Invalid;
                }
            },
            Err(e) => {
                println!("{}", format!("Failed to read config file: {}", e).red());
                return SetupResult::Invalid;
            }
        }
    }

    let node_id = DEFAULT_NODE_ID.to_string();

    match save_node_id_at(config_dir, &node_id) {
        Ok(_) => SetupResult::Connected(node_id),
        Err(e) => {
            println!("{}", format!("Failed to save node ID: {}", e).red());
            SetupResult::Invalid
        }
    }
}

pub async fn run_initial_setup() -> SetupResult {
    let config_dir = project_config_dir();
    let config_path = config_dir.join("user.json");

    if config_path.exists() {
        println!("\nThis node is already connected to an account");
    } else {
        println!("Using predefined node ID: {}", DEFAULT_NODE_ID);
    }

    run_setup_at(&config_dir)
}

/// Remove the `user.json` file from `config_dir` if present.
///
/// Testable core of [`clear_user_config`] with the target directory injected.
pub fn clear_user_config_at(config_dir: &Path) -> std::io::Result<()> {
    let config_path = config_dir.join("user.json");

    if config_path.exists() {
        fs::remove_file(config_path)?;
    }

    Ok(())
}

pub fn clear_user_config() -> std::io::Result<()> {
    clear_user_config_at(&project_config_dir())?;
    println!("User configuration cleared successfully!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn read_config(dir: &Path) -> UserConfig {
        let content = fs::read_to_string(dir.join("user.json")).expect("config file should exist");
        serde_json::from_str(&content).expect("config file should be valid JSON")
    }

    #[test]
    fn user_config_serde_round_trip() {
        let config = UserConfig {
            node_id: "abc123".to_string(),
            user_id: Some("user-1".to_string()),
        };

        let json = serde_json::to_string(&config).unwrap();
        let parsed: UserConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.node_id, "abc123");
        assert_eq!(parsed.user_id.as_deref(), Some("user-1"));
    }

    #[test]
    fn user_config_deserializes_with_null_user_id() {
        let parsed: UserConfig =
            serde_json::from_str(r#"{"node_id":"n1","user_id":null}"#).unwrap();
        assert_eq!(parsed.node_id, "n1");
        assert_eq!(parsed.user_id, None);
    }

    #[test]
    fn user_config_missing_node_id_fails() {
        let result = serde_json::from_str::<UserConfig>(r#"{"user_id":null}"#);
        assert!(result.is_err());
    }

    #[test]
    fn save_node_id_writes_readable_config() {
        let dir = TempDir::new().unwrap();
        save_node_id_at(dir.path(), "node-42").unwrap();

        let config = read_config(dir.path());
        assert_eq!(config.node_id, "node-42");
        assert_eq!(config.user_id, None);
    }

    #[test]
    fn save_node_id_creates_missing_directories() {
        let dir = TempDir::new().unwrap();
        let nested = dir.path().join("a").join("b");
        save_node_id_at(&nested, "deep").unwrap();

        assert!(nested.join("user.json").exists());
        assert_eq!(read_config(&nested).node_id, "deep");
    }

    #[test]
    fn run_setup_creates_default_config_when_absent() {
        let dir = TempDir::new().unwrap();
        match run_setup_at(dir.path()) {
            SetupResult::Connected(node_id) => assert_eq!(node_id, DEFAULT_NODE_ID),
            _ => panic!("expected Connected result"),
        }
        assert_eq!(read_config(dir.path()).node_id, DEFAULT_NODE_ID);
    }

    #[test]
    fn run_setup_reuses_existing_config() {
        let dir = TempDir::new().unwrap();
        save_node_id_at(dir.path(), "existing-node").unwrap();

        match run_setup_at(dir.path()) {
            SetupResult::Connected(node_id) => assert_eq!(node_id, "existing-node"),
            _ => panic!("expected Connected result"),
        }
    }

    #[test]
    fn run_setup_reports_invalid_on_corrupt_config() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("user.json"), "{ not valid json").unwrap();

        assert!(matches!(run_setup_at(dir.path()), SetupResult::Invalid));
    }

    #[test]
    fn clear_user_config_removes_existing_file() {
        let dir = TempDir::new().unwrap();
        save_node_id_at(dir.path(), "to-clear").unwrap();
        assert!(dir.path().join("user.json").exists());

        clear_user_config_at(dir.path()).unwrap();
        assert!(!dir.path().join("user.json").exists());
    }

    #[test]
    fn clear_user_config_is_noop_when_absent() {
        let dir = TempDir::new().unwrap();
        clear_user_config_at(dir.path()).unwrap();
        assert!(!dir.path().join("user.json").exists());
    }
}
