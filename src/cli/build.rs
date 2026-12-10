use std::collections::HashMap;
use std::path::Path;
use std::process::exit;
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use bollard::{Docker, API_DEFAULT_VERSION};
use futures_util::FutureExt;
use log::{info, warn};
use tokio::sync::Semaphore;
use tokio::task::{JoinError, JoinHandle};

use crate::builder::builder::Builder;
use crate::builder::graph::{self, PlannedRecipe};
use crate::builder::runner::{self, Endpoint};
use crate::builder::store::Store;

const RECIPE_FILENAME: &str = "ncbuild.json";

/// Read/write timeout for runner connections, matching bollard's default.
const RUNNER_TIMEOUT_SECONDS: u64 = 120;

/// How many recipes may build at once: the cap on concurrent
/// containers, so a large project does not overload the daemon.
const MAX_CONCURRENT_BUILDS: usize = 4;

/// The result of one recipe's build task, shared so every consumer
/// of a recipe can await the same dependency handle. The error is the
/// formatted error chain: sharing requires a `Clone` output, and the
/// chain is all the caller prints. `JoinError` is not `Clone`, so the
/// join result is mapped to a `String` first.
type SharedBuild = futures_util::future::Shared<
    futures_util::future::Map<
        JoinHandle<Result<(), String>>,
        fn(Result<Result<(), String>, JoinError>) -> Result<Result<(), String>, String>,
    >,
>;

/// The `map` of `SharedBuild`: fold the join error into the shared
/// result, so a panicked or cancelled build task surfaces as a
/// cloneable error message.
fn join_result(result: Result<Result<(), String>, JoinError>) -> Result<Result<(), String>, String> {
    result.map_err(|err| err.to_string())
}

pub fn build_cwd(keep_containers: bool, store: Option<&str>) {
    if let Err(err) = build_cwd_inner(keep_containers, store) {
        eprintln!("{:?}", err);
        exit(1);
    }
}

fn build_cwd_inner(keep_containers: bool, store: Option<&str>) -> Result<()> {
    let recipes = graph::load(RECIPE_FILENAME)?;
    // The recipe is loaded from the current directory, so the recipe
    // file's directory — the project root relative inputs resolve
    // against — is the current directory.
    let project_root =
        std::env::current_dir().context("failed to read the current directory")?;

    let store = Store::resolve(store)?;
    info!("Store path: {}", store.store_path());
    // Fail before any image is pulled or container run, so an
    // unwritable store root does not discard the build's work.
    std::fs::create_dir_all(store.store_path())
        .with_context(|| format!("failed to create the store root {}", store.store_path()))?;
    check_writable(store.store_path())?;

    // Plan the whole graph before connecting: hashing the inputs and
    // rejecting cycles are host-side work, so a broken project fails
    // before any image is pulled.
    let planned = graph::plan(&recipes, &store, &project_root)?;

    let runtime = tokio::runtime::Runtime::new()?;

    // One connection per distinct runner: recipes share a daemon when
    // they share a runner. Each daemon is probed now rather than at
    // the first pull: a present but dead socket would otherwise
    // surface as an unrelated image error. This also downgrades the
    // client API version to what the daemon supports.
    let mut builders: HashMap<Option<String>, Arc<Builder>> = HashMap::new();
    for recipe in &recipes {
        if builders.contains_key(&recipe.runner) {
            continue;
        }
        let (docker, endpoint) = connect(recipe.runner.as_deref())?;
        let docker = runtime
            .block_on(docker.negotiate_version())
            .with_context(|| format!("failed to reach {endpoint}: is the daemon running?"))?;
        builders.insert(
            recipe.runner.clone(),
            Arc::new(Builder {
                store: store.clone(),
                docker,
                keep_containers,
            }),
        );
    }

    let output_paths = runtime.block_on(build_graph(&planned, &builders))?;

    for output_path in &output_paths {
        println!("{}", output_path);
    }
    Ok(())
}

/// Build every planned recipe: each task awaits its dependencies'
/// handles, then takes one permit of the semaphore, so independent
/// recipes build concurrently — bounded by `MAX_CONCURRENT_BUILDS`
/// containers — and every consumer starts only after its
/// dependencies. `planned` is in topological order, so every
/// dependency's handle exists before its consumers spawn.
///
/// An up-to-date recipe (a cache hit) skips its container and only
/// logs. Returns the output paths in the same topological order. A
/// failed recipe fails the whole build with its error — after every
/// task has been awaited, so no container is left running — and any
/// further failure is logged.
async fn build_graph(
    planned: &[PlannedRecipe],
    builders: &HashMap<Option<String>, Arc<Builder>>,
) -> Result<Vec<String>> {
    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_BUILDS));
    let position_by_name: HashMap<&str, usize> = planned
        .iter()
        .enumerate()
        .map(|(position, item)| (item.recipe.name.as_str(), position))
        .collect();
    let mut handles: Vec<Option<SharedBuild>> = (0..planned.len()).map(|_| None).collect();
    for (position, item) in planned.iter().enumerate() {
        let mut dependency_handles = Vec::with_capacity(item.dependencies.len());
        for (name, _) in &item.dependencies {
            let dependency = position_by_name[name.as_str()];
            dependency_handles.push((
                name.clone(),
                handles[dependency]
                    .clone()
                    .expect("dependencies precede consumers"),
            ));
        }
        let builder = builders
            .get(&item.recipe.runner)
            .expect("every runner has a builder")
            .clone();
        let semaphore = semaphore.clone();
        let item = item.clone();
        handles[position] = Some(
            tokio::spawn(async move {
                for (name, handle) in dependency_handles {
                    match handle.await {
                        Ok(Ok(())) => {}
                        Ok(Err(message)) => {
                            return Err(format!(
                                "recipe {}: dependency {name} failed: {message}",
                                item.recipe.name
                            ));
                        }
                        Err(err) => {
                            return Err(format!(
                                "recipe {}: dependency {name} task failed: {err}",
                                item.recipe.name
                            ));
                        }
                    }
                }
                if item.up_to_date {
                    let output_path = item
                        .output_path
                        .to_str()
                        .ok_or_else(|| format!("output path is not valid UTF-8: {:?}", item.output_path))?;
                    info!(
                        "Recipe {} is up to date at {}",
                        item.recipe.name, output_path
                    );
                    return Ok(());
                }
                let _permit = semaphore
                    .acquire()
                    .await
                    .expect("the build semaphore is never closed");
                builder
                    .build(&item)
                    .await
                    .map(|_| ())
                    .map_err(|err| format!("{err:#}"))
            })
            // The cast pins the map's type to the `SharedBuild` alias:
            // a fn item is a distinct type from the fn pointer it
            // coerces to.
            .map(join_result as fn(_) -> _)
            .shared(),
        );
    }

    // Await every task before returning: returning on the first
    // error would drop the remaining handles mid-flight, leaving
    // their containers running with nobody left to remove them. The
    // first error is still the one reported; the others are logged.
    let mut output_paths = Vec::with_capacity(planned.len());
    let mut first_error: Option<anyhow::Error> = None;
    for (item, handle) in planned.iter().zip(handles) {
        match handle
            .expect("every recipe has a handle")
            .await
        {
            Ok(Ok(())) => {
                let output_path = item
                    .output_path
                    .to_str()
                    .ok_or_else(|| anyhow!("output path is not valid UTF-8: {:?}", item.output_path))?;
                output_paths.push(output_path.to_string());
            }
            Ok(Err(message)) => {
                if first_error.is_none() {
                    first_error = Some(anyhow!("{}", message));
                } else {
                    warn!("recipe {} also failed: {}", item.recipe.name, message);
                }
            }
            Err(message) => {
                if first_error.is_none() {
                    first_error = Some(anyhow!(
                        "recipe {} task failed: {}",
                        item.recipe.name,
                        message
                    ));
                } else {
                    warn!("recipe {} task also failed: {}", item.recipe.name, message);
                }
            }
        }
    }
    match first_error {
        Some(err) => Err(err),
        None => Ok(output_paths),
    }
}

/// Fail fast unless the build can actually write to the store root.
///
/// `create_dir_all` succeeds on an existing unwritable directory (e.g.
/// mode 555), which would otherwise surface as a permission error only
/// after the whole build ran. Creating and removing a scratch entry
/// probes the real failure mode.
fn check_writable(store_root: &str) -> Result<()> {
    let probe = Path::new(store_root).join(".ncbuild-write-probe");
    std::fs::File::create(&probe)
        .with_context(|| format!("store root {store_root} is not writable"))?;
    if let Err(err) = std::fs::remove_file(&probe) {
        // Unlikely (we just created it), but leaving the probe behind
        // would be surprising: report it rather than swallow it.
        return Err(anyhow!("failed to remove {:?}: {}", probe, err));
    }
    Ok(())
}

/// Connect to the daemon a `runner` value selects. Returns the client
/// and a human description of the endpoint for error reporting.
fn connect(runner: Option<&str>) -> Result<(Docker, String)> {
    match runner::resolve(runner)? {
        Endpoint::Default => {
            let description =
                "the default Docker connection (DOCKER_HOST or the local Docker socket)".to_string();
            info!("Runner: {description}");
            let docker =
                Docker::connect_with_defaults().context("failed to connect to Docker")?;
            Ok((docker, description))
        }
        Endpoint::UnixSocket(path) => {
            info!("Runner socket: {}", path.display());
            let path = path
                .to_str()
                .ok_or_else(|| anyhow!("runner socket path is not valid UTF-8: {:?}", path))?;
            let docker = Docker::connect_with_socket(path, RUNNER_TIMEOUT_SECONDS, API_DEFAULT_VERSION)
                .with_context(|| format!("failed to set up the runner socket {path}"))?;
            Ok((docker, format!("runner socket {path}")))
        }
        Endpoint::Tcp(address) => {
            // Unsecured HTTP, like the Docker CLI's tcp:// (port 2375)
            // semantics: bollard's HTTP constructor does not do TLS.
            info!("Runner tcp endpoint: tcp://{address}");
            let docker = Docker::connect_with_http(
                &format!("tcp://{address}"),
                RUNNER_TIMEOUT_SECONDS,
                API_DEFAULT_VERSION,
            )
            .with_context(|| format!("failed to set up the runner tcp endpoint tcp://{address}"))?;
            Ok((docker, format!("runner tcp endpoint tcp://{address}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn connect_uses_the_configured_socket() {
        let dir = std::env::temp_dir().join(format!("ncbuild-connect-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        let socket = dir.join("runner.sock");
        UnixListener::bind(&socket).expect("failed to bind test socket");

        let runner = format!("unix://{}", socket.display());
        // connect() resolves, validates and builds the Docker client; it
        // does not talk to the daemon, so a bare socket is enough.
        let (docker, description) =
            connect(Some(&runner)).expect("connects to an existing socket");

        // The client must target the configured socket, not silently fall
        // back to the default connection: Docker's Debug output carries the
        // client address.
        let socket_str = socket.to_str().expect("test socket path is UTF-8");
        let debug = format!("{:?}", docker);
        assert!(
            debug.contains(socket_str),
            "client should target {socket_str}, debug output: {debug}"
        );
        assert_eq!(description, format!("runner socket {}", socket_str));
    }

    #[test]
    fn connect_fails_on_missing_socket() {
        let err = connect(Some("unix:///nonexistent/ncbuild/sock"))
            .expect_err("socket does not exist");
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn connect_fails_on_unknown_runner() {
        let err = connect(Some("nerdctl")).expect_err("unknown runner");
        assert!(err.to_string().contains("unknown runner"));
    }

    fn temp_store_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ncbuild-store-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    #[test]
    fn check_writable_accepts_a_writable_root() {
        let dir = temp_store_dir("writable");
        check_writable(dir.to_str().unwrap()).expect("writable root passes");
        // The probe must not leave anything behind.
        assert!(!dir.join(".ncbuild-write-probe").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn check_writable_rejects_an_existing_read_only_root() {
        // create_dir_all succeeds on mode 555 directories, so this is
        // the failure mode the probe exists to catch.
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_store_dir("read-only");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let err = check_writable(dir.to_str().unwrap()).expect_err("root is read-only");
        assert!(err.to_string().contains("not writable"));
        // Restore write permission so the cleanup below can remove the dir.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn connect_targets_the_tcp_endpoint() {
        // connect() resolves, validates and builds the Docker client; it
        // does not talk to the daemon, so no listener is needed.
        let (docker, description) =
            connect(Some("tcp://127.0.0.1:2375")).expect("sets up the client");

        // The client must target the configured endpoint: Docker's Debug
        // output carries the client address (bollard strips the scheme).
        let debug = format!("{:?}", docker);
        assert!(
            debug.contains("127.0.0.1:2375"),
            "client should target 127.0.0.1:2375, debug output: {debug}"
        );
        assert_eq!(description, "runner tcp endpoint tcp://127.0.0.1:2375");
    }

    #[test]
    fn connect_fails_on_ssh_runner_with_hint() {
        let err = connect(Some("ssh://user@host")).expect_err("ssh is not supported yet");
        assert!(err.to_string().contains("not supported yet"));
    }
}
