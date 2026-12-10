use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use sha2::{Digest, Sha256};

use crate::builder::input_hash;
use crate::builder::recipe::Recipe;

#[derive(Debug, Clone)]
pub struct Store {
    pub store_path: String,
}

impl Store {
    /// Resolve the store root the build writes to.
    ///
    /// Precedence: the `--store` flag, then the `NCBUILD_STORE`
    /// environment variable, then the default: `$XDG_CACHE_HOME/ncbuild`,
    /// or `$HOME/.cache/ncbuild` when `XDG_CACHE_HOME` is not set (or
    /// not absolute, as the XDG spec requires).
    ///
    /// The store root does not change what a build produces, so like
    /// the runner it does not take part in the recipe hash.
    pub fn resolve(store_flag: Option<&str>) -> Result<Store> {
        let ncbuild_store = non_empty_var("NCBUILD_STORE");
        let xdg_cache_home = non_empty_var("XDG_CACHE_HOME");
        let home = non_empty_var("HOME");
        resolve_with(
            store_flag,
            ncbuild_store.as_deref(),
            xdg_cache_home.as_deref().map(Path::new),
            home.as_deref().map(Path::new),
        )
    }

    /// The content-addressed hash of a build: the recipe hash (see
    /// `Recipe::hash`, which pins the format) folded with the hash of
    /// the input contents (see `input_hash::hash`), then with the
    /// build hash of every dependency, in `depends_on` order.
    ///
    /// `inputs` must be the recipe's inputs resolved to absolute host
    /// paths (`Recipe::resolve_inputs`): the input hash covers their
    /// contents, and the recipe hash covers the inputs as written, so
    /// the same recipe built from the same input contents always
    /// yields the same hash — from any checkout path — and any input
    /// content change yields a different one. The runner is excluded,
    /// through the recipe hash, so it never changes store paths.
    ///
    /// A dependency's output is mounted into the build, so what the
    /// build produces depends on it; folding the dependency's build
    /// hash covers it transitively — it already covers the
    /// dependency's recipe and every input content — without reading
    /// the dependency's output from the store, so the hash stays
    /// independent of the store root and computable before the
    /// dependency has been built. Recipes without dependencies pass
    /// an empty slice and hash exactly as before the build graph.
    pub fn build_hash_with_dependencies(
        recipe: &Recipe,
        inputs: &[String],
        dependency_hashes: &[String],
    ) -> Result<String> {
        let input_hash = input_hash::hash(inputs)
            .with_context(|| format!("failed to hash the inputs of recipe {}", recipe.name))?;
        let mut hasher = Sha256::new();
        hasher.update(recipe.hash().as_bytes());
        hasher.update(input_hash.as_bytes());
        for dependency_hash in dependency_hashes {
            hasher.update(dependency_hash.as_bytes());
        }
        Ok(hex::encode(hasher.finalize()))
    }

    pub fn output_path(&self, build_hash: &str, recipe_name: &str) -> PathBuf {
        Path::new(&self.store_path).join(format!("{}-{}", build_hash, recipe_name))
    }

    pub fn store_path(&self) -> &str {
        &self.store_path
    }
}

fn non_empty_var(key: &str) -> Option<OsString> {
    std::env::var_os(key).filter(|value| !value.is_empty())
}

fn resolve_with(
    store_flag: Option<&str>,
    ncbuild_store: Option<&OsStr>,
    xdg_cache_home: Option<&Path>,
    home: Option<&Path>,
) -> Result<Store> {
    if let Some(store) = store_flag.filter(|store| !store.is_empty()) {
        return Ok(Store {
            store_path: store.to_string(),
        });
    }
    // Decoded only after the flag loses, so a non-UTF-8 NCBUILD_STORE
    // cannot poison an explicit valid --store.
    if let Some(store) = ncbuild_store.filter(|store| !store.is_empty()) {
        let store = store
            .to_str()
            .ok_or_else(|| anyhow!("NCBUILD_STORE is not valid UTF-8: {:?}", store))?;
        return Ok(Store {
            store_path: store.to_string(),
        });
    }
    // The XDG spec requires an absolute path; a relative value would
    // silently write into the current directory, so ignore it.
    let xdg_cache_home = xdg_cache_home.filter(|path| path.is_absolute());
    let default = match xdg_cache_home {
        Some(xdg_cache_home) => xdg_cache_home.join("ncbuild"),
        None => home
            .ok_or_else(|| {
                anyhow!(
                    "HOME is not set: cannot locate the default store, set --store or NCBUILD_STORE"
                )
            })?
            .join(".cache/ncbuild"),
    };
    let store_path = default
        .to_str()
        .ok_or_else(|| anyhow!("default store path is not valid UTF-8: {:?}", default))?
        .to_string();
    Ok(Store { store_path })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    fn resolve(
        store_flag: Option<&str>,
        ncbuild_store: Option<&str>,
        xdg_cache_home: Option<&str>,
        home: Option<&str>,
    ) -> Result<Store> {
        resolve_with(
            store_flag,
            ncbuild_store.map(OsStr::new),
            xdg_cache_home.map(Path::new),
            home.map(Path::new),
        )
    }

    #[test]
    fn flag_wins_over_env_and_default() {
        let store = resolve(
            Some("/flag/store"),
            Some("/env/store"),
            Some("/xdg"),
            Some("/home/tester"),
        )
        .unwrap();
        assert_eq!(store.store_path(), "/flag/store");
    }

    #[test]
    fn env_wins_over_default() {
        let store = resolve(None, Some("/env/store"), Some("/xdg"), Some("/home/tester"))
            .unwrap();
        assert_eq!(store.store_path(), "/env/store");
    }

    #[test]
    fn default_uses_xdg_cache_home() {
        let store = resolve(None, None, Some("/xdg"), Some("/home/tester")).unwrap();
        assert_eq!(store.store_path(), "/xdg/ncbuild");
    }

    #[test]
    fn default_falls_back_to_home_cache() {
        let store = resolve(None, None, None, Some("/home/tester")).unwrap();
        assert_eq!(store.store_path(), "/home/tester/.cache/ncbuild");
    }

    #[test]
    fn relative_xdg_cache_home_is_ignored() {
        // The XDG spec requires an absolute path; a relative value
        // would silently write into the current directory.
        let store = resolve(None, None, Some("relative/xdg"), Some("/home/tester")).unwrap();
        assert_eq!(store.store_path(), "/home/tester/.cache/ncbuild");
    }

    #[test]
    fn non_utf8_env_does_not_poison_the_flag() {
        // The env value is decoded only after the flag loses, so an
        // explicit valid --store still wins over a non-UTF-8 NCBUILD_STORE.
        let store = resolve_with(
            Some("/flag/store"),
            Some(OsStr::from_bytes(b"\xff\xfe")),
            None,
            None,
        )
        .unwrap();
        assert_eq!(store.store_path(), "/flag/store");
    }

    #[test]
    fn non_utf8_env_without_flag_fails() {
        let err =
            resolve_with(None, Some(OsStr::from_bytes(b"\xff\xfe")), None, None).unwrap_err();
        assert!(err.to_string().contains("NCBUILD_STORE"));
    }

    #[test]
    fn empty_flag_and_env_fall_through_to_default() {
        // An empty value is treated as unset, like the runner env vars.
        let store = resolve(Some(""), Some(""), Some("/xdg"), Some("/home/tester")).unwrap();
        assert_eq!(store.store_path(), "/xdg/ncbuild");
    }

    #[test]
    fn no_home_and_no_override_fails() {
        let err = resolve(None, None, None, None).unwrap_err();
        assert!(err.to_string().contains("HOME"));
        assert!(err.to_string().contains("--store"));
    }

    #[test]
    fn output_path_is_under_the_store_root() {
        let recipe = Recipe {
            name: "hello".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
            depends_on: Vec::new(),
        };
        let store = resolve(Some("/store"), None, None, None).unwrap();
        let build_hash = Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap();
        let output_path = store.output_path(&build_hash, &recipe.name);
        assert_eq!(
            output_path,
            Path::new("/store").join(format!("{}-hello", build_hash))
        );
    }

    #[test]
    fn resolve_reads_env() {
        // env::set_var is process-global: serialize env-dependent tests.
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        let previous_ncbuild_store = std::env::var_os("NCBUILD_STORE");
        unsafe { std::env::set_var("NCBUILD_STORE", "/env/store") };
        let result = Store::resolve(None);
        match previous_ncbuild_store {
            Some(value) => unsafe { std::env::set_var("NCBUILD_STORE", value) },
            None => unsafe { std::env::remove_var("NCBUILD_STORE") },
        }

        assert_eq!(result.unwrap().store_path(), "/env/store");
    }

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
            depends_on: Vec::new(),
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

        let recipe = recipe_with_input(file.to_str().unwrap());
        let first = store.output_path(
            &Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(),
            "test",
        );
        std::fs::write(&file, b"two").unwrap();
        let second = store.output_path(
            &Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(),
            "test",
        );

        assert_ne!(first, second);
    }

    #[test]
    fn same_inputs_same_output_path() {
        let dir = temp_dir_for("same-path");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"same").unwrap();
        let store = store_in(&dir);

        let recipe = recipe_with_input(file.to_str().unwrap());
        let first = store.output_path(
            &Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(),
            "test",
        );
        let second = store.output_path(
            &Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(),
            "test",
        );

        assert_eq!(first, second);
    }

    #[test]
    fn build_hash_is_independent_of_the_checkout_path() {
        // The recipe hash covers inputs as written and the input hash
        // covers contents only, so the same recipe checked out at two
        // different paths must build to the same store path.
        let checkout_a = temp_dir_for("checkout-a");
        let checkout_b = temp_dir_for("checkout-b");
        let recipe = recipe_with_input("input/greeting.txt");
        for checkout in [&checkout_a, &checkout_b] {
            std::fs::create_dir_all(checkout.join("input")).expect("failed to create the input dir");
            std::fs::write(checkout.join("input/greeting.txt"), b"same contents")
                .expect("failed to write the input");
        }
        let hash_a = Store::build_hash_with_dependencies(&recipe, &recipe.resolve_inputs(&checkout_a).unwrap(), &[])
            .unwrap();
        let hash_b = Store::build_hash_with_dependencies(&recipe, &recipe.resolve_inputs(&checkout_b).unwrap(), &[])
            .unwrap();
        assert_eq!(hash_a, hash_b);

        // The contents still matter: change one checkout's input and
        // the store path moves.
        std::fs::write(checkout_b.join("input/greeting.txt"), b"changed").unwrap();
        let changed = Store::build_hash_with_dependencies(&recipe, &recipe.resolve_inputs(&checkout_b).unwrap(), &[])
            .unwrap();
        assert_ne!(changed, hash_b);
    }

    #[test]
    fn runner_does_not_change_build_hash() {
        let dir = temp_dir_for("runner");
        let file = dir.join("input.txt");
        std::fs::write(&file, b"content").unwrap();

        let mut recipe = recipe_with_input(file.to_str().unwrap());
        let without_runner = Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap();
        recipe.runner = Some("orbstack".to_string());
        assert_eq!(Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(), without_runner);
    }

    #[test]
    fn missing_input_fails_loudly() {
        let recipe = recipe_with_input("/nonexistent/ncbuild-store-test/input");
        let err = Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap_err();
        assert!(err.to_string().contains("failed to hash"));
    }

    #[test]
    fn dependency_hashes_change_the_build_hash() {
        // A dependency's output is mounted into the build, so its
        // identity is folded into the consumer's build hash.
        let recipe = Recipe {
            name: "world".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
            depends_on: vec!["hello".to_string()],
        };
        let first = Store::build_hash_with_dependencies(
            &recipe,
            &recipe.inputs,
            &["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string()],
        )
        .unwrap();
        let second = Store::build_hash_with_dependencies(
            &recipe,
            &recipe.inputs,
            &["bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string()],
        )
        .unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn no_dependencies_hash_like_build_hash() {
        // Recipes without dependencies keep their historical build
        // hash: the graph scheduling must not change their store paths.
        let recipe = Recipe {
            name: "hello".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: None,
            depends_on: Vec::new(),
        };
        // The golden value is the pre-build-graph build hash: the
        // recipe hash pinned by Recipe::hash's own test folded with
        // the hash of no inputs.
        assert_eq!(
            Store::build_hash_with_dependencies(&recipe, &recipe.inputs, &[]).unwrap(),
            "7a159c4a191950697f28a1ee5bffa6f36b20ed0cf339a1dfea6177e48c768dba"
        );
    }
}
