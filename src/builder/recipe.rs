use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;

#[derive(Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
}

impl Recipe {
    pub fn from_file(path: &str) -> Result<Recipe> {
        let file = File::open(path).with_context(|| format!("failed to open {}", path))?;
        let recipe =
            serde_json::from_reader(file).with_context(|| format!("failed to parse {}", path))?;
        Ok(recipe)
    }

    pub fn hash(&self) -> String {
        let summary = format!("{}{}", self.name, self.executable);
        hex::encode(Sha256::digest(summary.as_bytes()))[..16].to_string()
    }
}
