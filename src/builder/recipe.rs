use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;

#[derive(Debug, Serialize, Deserialize)]
pub struct Recipe {
    /// The name of the recipe
    pub name: String,
    /// The Docker image to use to build the output within
    pub build_docker_image: String,
    /// Inputs
    #[serde(default)]
    pub inputs: Vec<String>,
    /// The executable to run within the Docker container
    pub executable: String,
    /// The arguments to pass to the executable
    #[serde(default)]
    pub args: Vec<String>,
    /// The OCI runner to run the build with: a well-known runner name
    /// ("docker", "orbstack", "colima", "colima:<profile>", "podman"), an
    /// explicit unix socket ("unix:///path/to/socket") or a remote daemon
    /// ("tcp://host:port"). None uses the default Docker connection.
    ///
    /// The runner does not change what the build produces, so it does
    /// not take part in the recipe hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<String>,
}

/// The fields of `Recipe` that define what a build produces. `Recipe::hash`
/// serializes this view so that fields which do not affect the output
/// (e.g. `runner`) cannot change store paths.
///
/// Fields are mirrored by hand instead of serializing `Recipe` and removing
/// local keys, because `serde_json::Value` reorders keys and would change
/// every existing recipe hash. New recipe fields must be added here if and
/// only if they affect the build output; `hash_view_covers_recipe` enforces
/// this at test time.
#[derive(Serialize)]
struct RecipeHashView<'a> {
    name: &'a str,
    build_docker_image: &'a str,
    inputs: &'a [String],
    executable: &'a str,
    args: &'a [String],
}

impl Recipe {
    pub fn from_file(path: &str) -> Result<Recipe> {
        let file = File::open(path).with_context(|| format!("failed to open {}", path))?;
        let recipe =
            serde_json::from_reader(file).with_context(|| format!("failed to parse {}", path))?;
        Ok(recipe)
    }

    pub fn hash(&self) -> String {
        // serde_json serializes struct fields in declaration order, making
        // this hash stable for a given recipe definition.
        let canonical = serde_json::to_string(&RecipeHashView {
            name: &self.name,
            build_docker_image: &self.build_docker_image,
            inputs: &self.inputs,
            executable: &self.executable,
            args: &self.args,
        })
        .expect("recipe serialization cannot fail");
        hex::encode(Sha256::digest(canonical.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello_recipe() -> Recipe {
        Recipe {
            name: "hello".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
        }
    }

    #[test]
    fn hash_is_stable() {
        // Pins the hash format: field order and canonical JSON shape.
        // If this test breaks, every recipe output path changes.
        assert_eq!(
            hello_recipe().hash(),
            "6bd851f38ec7e8f9a89ebdf60f48145ae3a43d69325be6d1bfd9e0f1b5865294"
        );
    }

    #[test]
    fn hash_view_covers_recipe() {
        // Guards the hand-mirrored view: a new output-affecting Recipe
        // field that is forgotten in RecipeHashView would silently stop
        // changing the hash, colliding distinct recipes on one store
        // path. Compare serialized key sets, minus the fields that are
        // deliberately excluded from the hash.
        let mut recipe = hello_recipe();
        recipe.runner = Some("docker".to_string());
        let recipe_keys: Vec<String> = serde_json::to_value(&recipe)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| *k != "runner")
            .cloned()
            .collect();
        let view_keys: Vec<String> = serde_json::to_value(RecipeHashView {
            name: &recipe.name,
            build_docker_image: &recipe.build_docker_image,
            inputs: &recipe.inputs,
            executable: &recipe.executable,
            args: &recipe.args,
        })
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
        assert_eq!(recipe_keys, view_keys);
    }

    #[test]
    fn runner_does_not_change_hash() {
        let mut recipe = hello_recipe();
        let without_runner = recipe.hash();
        recipe.runner = Some("orbstack".to_string());
        assert_eq!(recipe.hash(), without_runner);
    }

    #[test]
    fn colima_profile_runner_does_not_change_hash() {
        let mut recipe = hello_recipe();
        let without_runner = recipe.hash();
        recipe.runner = Some("colima:work".to_string());
        assert_eq!(recipe.hash(), without_runner);
    }

    #[test]
    fn parses_recipe_without_runner() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"name":"hello","build_docker_image":"alpine","executable":"/bin/sh"}"#,
        )
        .expect("valid recipe");
        assert_eq!(recipe.runner, None);
    }

    #[test]
    fn parses_recipe_with_runner() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"name":"hello","build_docker_image":"alpine","executable":"/bin/sh","runner":"colima"}"#,
        )
        .expect("valid recipe");
        assert_eq!(recipe.runner.as_deref(), Some("colima"));
    }
}
