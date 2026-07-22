use colored::Colorize;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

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

fn config_dir() -> io::Result<PathBuf> {
    ProjectDirs::from("xyz", "nexus", "cli")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .ok_or_else(|| {
            io::Error::new(
                ErrorKind::NotFound,
                "could not determine a config directory for this platform",
            )
        })
}

fn config_path() -> io::Result<PathBuf> {
    Ok(config_dir()?.join("user.json"))
}

fn save_node_id(node_id: &str) -> io::Result<()> {
    let dir = config_dir()?;
    let config_path = dir.join("user.json");

    let config = UserConfig {
        node_id: node_id.to_string(),
        user_id: None,
    };

    fs::create_dir_all(&dir)?;
    let serialized = serde_json::to_string_pretty(&config)
        .map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    fs::write(&config_path, serialized)?;

    println!("Node ID {} saved successfully!", node_id);
    Ok(())
}

pub async fn run_initial_setup() -> SetupResult {
    let config_path = match config_path() {
        Ok(path) => path,
        Err(e) => {
            eprintln!(
                "{}",
                format!("Failed to determine config directory: {}", e).red()
            );
            return SetupResult::Invalid;
        }
    };

    // Cek apakah ada konfigurasi yang sudah tersimpan
    if config_path.exists() {
        println!("\nThis node is already connected to an account");

        match fs::read_to_string(&config_path) {
            Ok(content) => match serde_json::from_str::<UserConfig>(&content) {
                Ok(user_config) => {
                    println!("\nUsing existing node ID: {}", user_config.node_id);
                    return SetupResult::Connected(user_config.node_id);
                }
                Err(e) => {
                    eprintln!("{}", format!("Failed to parse config file: {}", e).red());
                    return SetupResult::Invalid;
                }
            },
            Err(e) => {
                eprintln!("{}", format!("Failed to read config file: {}", e).red());
                return SetupResult::Invalid;
            }
        }
    }

    // Gunakan node_id yang sudah ditentukan tanpa meminta input pengguna
    let node_id = "NODE_ID_MU".to_string();
    println!("Using predefined node ID: {}", node_id);

    match save_node_id(&node_id) {
        Ok(_) => SetupResult::Connected(node_id),
        Err(e) => {
            eprintln!("{}", format!("Failed to save node ID: {}", e).red());
            SetupResult::Invalid
        }
    }
}

pub fn clear_user_config() -> io::Result<()> {
    let config_path = config_path()?;

    if config_path.exists() {
        fs::remove_file(config_path)?;
        println!("User configuration cleared successfully!");
    }

    Ok(())
}