use std::path::{Path, PathBuf};

use crate::builder::recipe::Recipe;

pub struct Store {
    pub store_path: String,
}

impl Store {
    pub fn output_path(&self, recipe: &Recipe) -> PathBuf {
        Path::new(&self.store_path).join(format!("{}-{}", recipe.hash(), recipe.name))
    }

    pub fn store_path(&self) -> &str {
        &self.store_path
    }
}
