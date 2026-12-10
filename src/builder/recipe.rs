use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    /// The name of the recipe
    pub name: String,
    /// The Docker image to use to build the output within
    pub build_docker_image: String,
    /// Inputs
    ///
    /// Paths are hashed as written: a relative input hashes the same
    /// wherever the project is checked out, and the resolved contents
    /// are covered by the input hash (see `resolve_inputs`).
    #[serde(default)]
    pub inputs: Vec<String>,
    /// The executable to run within the Docker container
    pub executable: String,
    /// The arguments to pass to the executable
    #[serde(default)]
    pub args: Vec<String>,
    /// The names of recipes this recipe builds after. The output of
    /// each dependency is bind-mounted read-only at
    /// `/ncbuild/store/<recipe name>` inside the build container, and
    /// the dependency's build hash is folded into this recipe's build
    /// hash, so a rebuilt dependency changes this recipe's store path.
    ///
    /// Serialized only when non-empty, like `runner`'s exclusion in
    /// `RecipeHashView`: recipes without dependencies keep their
    /// historical recipe hash.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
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
    #[serde(skip_serializing_if = "no_dependencies")]
    depends_on: &'a [String],
}

/// Whether a recipe declares no dependencies. The hash view omits the
/// field then, keeping the recipe hash of dependency-less recipes —
/// every recipe so far — unchanged by this field.
fn no_dependencies(depends_on: &&[String]) -> bool {
    depends_on.is_empty()
}

impl Recipe {
    /// Read the recipes of a project file: one recipe for a JSON
    /// object, several for a JSON array. The shape is parsed first and
    /// each recipe of a list is then parsed on its own, so a bad
    /// recipe is reported with its index and its field error — an
    /// untagged enum would bury both in a generic "no variant
    /// matched".
    pub fn all_from_file(path: &str) -> Result<Vec<Recipe>> {
        let mut file = File::open(path).with_context(|| format!("failed to open {}", path))?;
        let mut content = String::new();
        file.read_to_string(&mut content)
            .with_context(|| format!("failed to read {}", path))?;
        let shape: serde_json::Value =
            serde_json::from_str(&content).with_context(|| format!("failed to parse {}", path))?;
        match shape {
            serde_json::Value::Array(recipe_values) => {
                if recipe_values.is_empty() {
                    return Err(anyhow!(
                        "failed to parse {}: the recipe list is empty",
                        path
                    ));
                }
                let mut recipes = Vec::with_capacity(recipe_values.len());
                for (index, value) in recipe_values.iter().enumerate() {
                    let recipe: Recipe = serde_json::from_value(value.clone()).with_context(
                        || format!("failed to parse the recipe at index {} in {}", index, path),
                    )?;
                    recipes.push(recipe);
                }
                Ok(recipes)
            }
            serde_json::Value::Object(_) => {
                let recipe: Recipe = serde_json::from_str(&content)
                    .with_context(|| format!("failed to parse {}", path))?;
                Ok(vec![recipe])
            }
            other => Err(anyhow!(
                "failed to parse {}: expected a recipe object or a list of recipes, found {}",
                path,
                other
            )),
        }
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
            depends_on: &self.depends_on,
        })
        .expect("recipe serialization cannot fail");
        hex::encode(Sha256::digest(canonical.as_bytes()))
    }

    /// Resolve the recipe's inputs to absolute host paths, against
    /// `project_root`: the recipe file's directory. Relative inputs
    /// become `<project_root>/<input>`; absolute inputs are returned
    /// unchanged. A relative input that escapes `project_root` via
    /// `..` — or resolves to the root itself — is an error: a recipe
    /// must not reach outside the project it builds.
    ///
    /// Resolution is lexical, without consulting the filesystem:
    /// like the recipe hash, the result depends only on the recipe
    /// as written, never on the checkout path. Containment is
    /// lexical too: a symlink inside the project that points outside
    /// is followed at mount time, and its target's content is not
    /// covered by the input hash.
    pub fn resolve_inputs(&self, project_root: &Path) -> Result<Vec<String>> {
        self.inputs
            .iter()
            .map(|input| resolve_input(input, project_root))
            .collect()
    }
}

/// Resolve one input against the project root. The resolved path
/// tracks how many components were pushed below the root: a `..`
/// popping past the root escapes it, and no component pushed means
/// the input names the root itself.
fn resolve_input(input: &str, project_root: &Path) -> Result<String> {
    let path = Path::new(input);
    if path.is_absolute() {
        return Ok(input.to_string());
    }
    let mut resolved = project_root.to_path_buf();
    let mut depth = 0usize;
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return Err(anyhow!(
                        "input {input:?} escapes the project root: relative inputs resolve against the recipe's directory and must stay under it"
                    ));
                }
                depth -= 1;
                resolved.pop();
            }
            _ => {
                depth += 1;
                resolved.push(component.as_os_str());
            }
        }
    }
    if depth == 0 {
        return Err(anyhow!(
            "input {input:?} resolves to the project root: relative inputs must name a file or directory under the recipe's directory"
        ));
    }
    resolved
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("resolved input path is not valid UTF-8: {:?}", resolved))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn hello_recipe() -> Recipe {
        Recipe {
            name: "hello".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
            depends_on: Vec::new(),
        }
    }

    fn recipe_with_inputs(inputs: &[&str]) -> Recipe {
        let mut recipe = hello_recipe();
        recipe.inputs = inputs.iter().map(|s| s.to_string()).collect();
        recipe
    }

    #[test]
    fn hash_is_stable() {
        // Pins the hash format: field order and canonical JSON shape.
        // If this test breaks, every recipe output path changes. The
        // recipe has no dependencies: an empty `depends_on` is not
        // serialized, keeping the hash of dependency-less recipes
        // unchanged by this field.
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
        recipe.depends_on = vec!["dep".to_string()];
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
            depends_on: &recipe.depends_on,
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

    #[test]
    fn resolve_inputs_resolves_relative_paths_against_the_project_root() {
        let recipe = recipe_with_inputs(&["input/greeting.txt", "./input/frames/"]);
        assert_eq!(
            recipe.resolve_inputs(Path::new("/home/me/app")).unwrap(),
            vec![
                "/home/me/app/input/greeting.txt",
                "/home/me/app/input/frames"
            ]
        );
    }

    #[test]
    fn resolve_inputs_keeps_absolute_paths_unchanged() {
        let recipe = recipe_with_inputs(&["/home/me/data/frames", "/etc/ncbuild.conf"]);
        assert_eq!(
            recipe.resolve_inputs(Path::new("/home/me/app")).unwrap(),
            vec!["/home/me/data/frames", "/etc/ncbuild.conf"]
        );
    }

    #[test]
    fn resolve_inputs_stays_inside_the_root_lexically() {
        // "input/../src" never leaves the root, so it resolves like
        // "src": only inputs popping past the root are rejected.
        let recipe = recipe_with_inputs(&["input/../src"]);
        assert_eq!(
            recipe.resolve_inputs(Path::new("/home/me/app")).unwrap(),
            vec!["/home/me/app/src"]
        );
    }

    #[test]
    fn resolve_inputs_rejects_escaping_the_project_root() {
        for input in ["../outside.txt", "input/../../outside.txt"] {
            let recipe = recipe_with_inputs(&[input]);
            let err = recipe
                .resolve_inputs(Path::new("/home/me/app"))
                .expect_err("escapes the project root");
            assert!(
                err.to_string().contains("escapes the project root"),
                "unexpected error for {input:?}: {err}"
            );
        }
    }

    #[test]
    fn resolve_inputs_rejects_inputs_resolving_to_the_root() {
        // Mounting the whole project would silently expose files the
        // recipe does not name, so the root itself is not an input.
        for input in ["", "."] {
            let recipe = recipe_with_inputs(&[input]);
            let err = recipe
                .resolve_inputs(Path::new("/home/me/app"))
                .expect_err("resolves to the project root");
            assert!(
                err.to_string().contains("resolves to the project root"),
                "unexpected error for {input:?}: {err}"
            );
        }
    }

    #[test]
    fn parses_recipe_without_depends_on() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"name":"hello","build_docker_image":"alpine","executable":"/bin/sh"}"#,
        )
        .expect("valid recipe");
        assert!(recipe.depends_on.is_empty());
    }

    #[test]
    fn parses_recipe_with_depends_on() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"name":"world","build_docker_image":"alpine","executable":"/bin/sh","depends_on":["hello"]}"#,
        )
        .expect("valid recipe");
        assert_eq!(recipe.depends_on, vec!["hello".to_string()]);
    }

    #[test]
    fn depends_on_changes_the_hash() {
        // Dependencies are mounted into the build, so they must change
        // the recipe hash — and with it the store path.
        let mut recipe = hello_recipe();
        let without_deps = recipe.hash();
        recipe.depends_on = vec!["hello".to_string()];
        assert_ne!(recipe.hash(), without_deps);
    }

    #[test]
    fn empty_depends_on_hashes_like_no_depends_on() {
        let mut recipe = hello_recipe();
        recipe.depends_on = Vec::new();
        assert_eq!(recipe.hash(), hello_recipe().hash());
    }

    /// Create a fresh temp directory for one test.
    fn temp_dir_for(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ncbuild-recipe-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    #[test]
    fn all_from_file_reads_a_single_recipe() {
        let dir = temp_dir_for("single");
        let path = dir.join("ncbuild.json");
        std::fs::write(
            &path,
            r#"{"name":"hello","build_docker_image":"alpine","executable":"/bin/sh"}"#,
        )
        .unwrap();
        let recipes = Recipe::all_from_file(path.to_str().unwrap()).unwrap();
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].name, "hello");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_from_file_reads_a_list_of_recipes() {
        let dir = temp_dir_for("list");
        let path = dir.join("ncbuild.json");
        std::fs::write(
            &path,
            r#"[
                {"name":"hello","build_docker_image":"alpine","executable":"/bin/sh"},
                {"name":"world","build_docker_image":"alpine","executable":"/bin/sh","depends_on":["hello"]}
            ]"#,
        )
        .unwrap();
        let recipes = Recipe::all_from_file(path.to_str().unwrap()).unwrap();
        assert_eq!(recipes.len(), 2);
        assert_eq!(recipes[1].depends_on, vec!["hello".to_string()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_from_file_names_the_bad_recipe_of_a_list() {
        // An untagged enum reports "data did not match any variant"
        // for this file, with no index and no field.
        let dir = temp_dir_for("bad-recipe");
        let path = dir.join("ncbuild.json");
        std::fs::write(
            &path,
            r#"[
                {"name":"hello","build_docker_image":"alpine","executable":"/bin/sh"},
                {"name":"world","build_docker_image":"alpine"}
            ]"#,
        )
        .unwrap();
        let err = Recipe::all_from_file(path.to_str().unwrap()).unwrap_err();
        let chain = format!("{:#}", err);
        assert!(chain.contains("index 1"), "no index in: {chain}");
        assert!(chain.contains("missing field"), "no field error in: {chain}");
        assert!(chain.contains("executable"), "no field name in: {chain}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_from_file_rejects_an_empty_list() {
        let dir = temp_dir_for("empty-list");
        let path = dir.join("ncbuild.json");
        std::fs::write(&path, "[]").unwrap();
        let err = Recipe::all_from_file(path.to_str().unwrap()).unwrap_err();
        assert!(err.to_string().contains("empty"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_from_file_rejects_a_non_object_non_list() {
        let dir = temp_dir_for("bad-shape");
        let path = dir.join("ncbuild.json");
        std::fs::write(&path, "42").unwrap();
        let err = Recipe::all_from_file(path.to_str().unwrap()).unwrap_err();
        assert!(err.to_string().contains("expected a recipe object or a list of recipes"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn all_from_file_keeps_single_recipe_errors_precise() {
        // The single-recipe object is parsed from the file text, so
        // errors keep the line and column serde reports.
        let dir = temp_dir_for("bad-single");
        let path = dir.join("ncbuild.json");
        std::fs::write(&path, r#"{"name":"hello","build_docker_image":"alpine"}"#).unwrap();
        let err = Recipe::all_from_file(path.to_str().unwrap()).unwrap_err();
        let chain = format!("{:#}", err);
        assert!(chain.contains("missing field"), "no field error in: {chain}");
        assert!(chain.contains("executable"), "no field name in: {chain}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
