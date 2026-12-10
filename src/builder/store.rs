use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use crate::builder::input_hash;
use crate::builder::recipe::Recipe;

pub struct Store {
    pub store_path: String,
}

impl Store {
    /// The content-addressed hash of a build: the recipe hash (see
    /// `Recipe::hash`, which pins the format) folded with the hash of
    /// the input contents (see `input_hash::hash`). The same recipe
    /// built from the same input contents always yields the same hash,
    /// and any input content change yields a different one. The
    /// runner is excluded, through the recipe hash, so it never
    /// changes store paths.
    pub fn build_hash(recipe: &Recipe) -> Result<String> {
        let input_hash = input_hash::hash(&recipe.inputs)
            .with_context(|| format!("failed to hash the inputs of recipe {}", recipe.name))?;
        let mut hasher = Sha256::new();
        hasher.update(recipe.hash().as_bytes());
        hasher.update(input_hash.as_bytes());
        Ok(hex::encode(hasher.finalize()))
    }

    pub fn output_path(&self, build_hash: &str, recipe_name: &str) -> PathBuf {
        Path::new(&self.store_path).join(format!("{}-{}", build_hash, recipe_name))
    }

    pub fn store_path(&self) -> &str {
        &self.store_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Create a fresh temp directory for one test.
    fn temp_dir_for(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ncbuild-store-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    fn recipe_with_input(input: &str) -> Recipe {
        Recipe {
            name: "test".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: vec![input.to_string()],
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
        }
    }

    fn store_in(dir: &Path) -> Store {
        Store {
            store_path: dir.join("store").to_str().unwrap().to_string(),
        }
    }

    #[test]
    fn output_path_changes_with_input_content() {
        let dir = temp_dir_for("content-change");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"one").unwrap();
        let store = store_in(&dir);

        let first = store
            .output_path(&Store::build_hash(&recipe_with_input(file.to_str().unwrap())).unwrap(), "test");
        std::fs::write(&file, b"two").unwrap();
        let second = store
            .output_path(&Store::build_hash(&recipe_with_input(file.to_str().unwrap())).unwrap(), "test");

        assert_ne!(first, second);
    }

    #[test]
    fn same_inputs_same_output_path() {
        let dir = temp_dir_for("same-path");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"same").unwrap();
        let store = store_in(&dir);

        let first = store
            .output_path(&Store::build_hash(&recipe_with_input(file.to_str().unwrap())).unwrap(), "test");
        let second = store
            .output_path(&Store::build_hash(&recipe_with_input(file.to_str().unwrap())).unwrap(), "test");

        assert_eq!(first, second);
    }

    #[test]
    fn runner_does_not_change_build_hash() {
        let dir = temp_dir_for("runner");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"content").unwrap();

        let mut recipe = recipe_with_input(file.to_str().unwrap());
        let without_runner = Store::build_hash(&recipe).unwrap();
        recipe.runner = Some("orbstack".to_string());
        assert_eq!(Store::build_hash(&recipe).unwrap(), without_runner);
    }

    #[test]
    fn missing_input_fails_loudly() {
        let recipe = recipe_with_input("/nonexistent/ncbuild-store-test/input");
        let err = Store::build_hash(&recipe).unwrap_err();
        assert!(err.to_string().contains("failed to hash"));
    }
}
