use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use crate::builder::recipe::Recipe;

#[derive(Debug)]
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

    pub fn output_path(&self, recipe: &Recipe) -> PathBuf {
        Path::new(&self.store_path).join(format!("{}-{}", recipe.hash(), recipe.name))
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
        };
        let store = resolve(Some("/store"), None, None, None).unwrap();
        let output_path = store.output_path(&recipe);
        assert_eq!(
            output_path,
            Path::new("/store").join(format!("{}-hello", recipe.hash()))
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
}
