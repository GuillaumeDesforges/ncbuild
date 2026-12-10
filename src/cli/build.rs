use anyhow::{anyhow, Context, Result};
use bollard::{Docker, API_DEFAULT_VERSION};
use log::info;
use std::path::Path;
use std::process::exit;

use crate::builder::builder::Builder;
use crate::builder::recipe::Recipe;
use crate::builder::runner::{self, Endpoint};
use crate::builder::store::Store;

const RECIPE_FILENAME: &str = "ncbuild.json";

/// Read/write timeout for runner connections, matching bollard's default.
const RUNNER_TIMEOUT_SECONDS: u64 = 120;

pub fn build_cwd(keep_containers: bool, store: Option<&str>) {
    if let Err(err) = build_cwd_inner(keep_containers, store) {
        eprintln!("{:?}", err);
        exit(1);
    }
}

fn build_cwd_inner(keep_containers: bool, store: Option<&str>) -> Result<()> {
    let recipe = Recipe::from_file(RECIPE_FILENAME)?;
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

    let (docker, endpoint) = connect(&recipe)?;

    let runtime = tokio::runtime::Runtime::new()?;
    // Probe the daemon now rather than at the first pull: a present but
    // dead socket would otherwise surface as an unrelated image error.
    // This also downgrades the client API version to what the daemon
    // supports.
    let docker = runtime
        .block_on(docker.negotiate_version())
        .with_context(|| format!("failed to reach {endpoint}: is the daemon running?"))?;

    let builder = Builder {
        store,
        docker,
        keep_containers,
    };

    let output_path = runtime.block_on(builder.build(&recipe, &project_root))?;

    println!("{}", output_path);
    Ok(())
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

/// Connect to the daemon the recipe's runner selects.
/// Returns the client and a human description of the endpoint for
/// error reporting.
fn connect(recipe: &Recipe) -> Result<(Docker, String)> {
    match runner::resolve(recipe.runner.as_deref())? {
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
                .with_context(|| format!("failed to set up the runner socket {}", path))?;
            Ok((docker, format!("runner socket {}", path)))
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

    fn recipe_with_runner(runner: Option<&str>) -> Recipe {
        Recipe {
            name: "test".to_string(),
            build_docker_image: "alpine".to_string(),
            inputs: Vec::new(),
            executable: "/bin/sh".to_string(),
            args: Vec::new(),
            runner: runner.map(str::to_string),
        }
    }

    #[test]
    fn connect_uses_the_configured_socket() {
        let dir = std::env::temp_dir().join(format!("ncbuild-connect-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        let socket = dir.join("runner.sock");
        UnixListener::bind(&socket).expect("failed to bind test socket");

        let runner = Some(format!("unix://{}", socket.display()));
        // connect() resolves, validates and builds the Docker client; it
        // does not talk to the daemon, so a bare socket is enough.
        let (docker, description) =
            connect(&recipe_with_runner(runner.as_deref())).expect("connects to an existing socket");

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
        let err = connect(&recipe_with_runner(Some("unix:///nonexistent/ncbuild/sock")))
            .expect_err("socket does not exist");
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn connect_fails_on_unknown_runner() {
        let err = connect(&recipe_with_runner(Some("nerdctl"))).expect_err("unknown runner");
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
            connect(&recipe_with_runner(Some("tcp://127.0.0.1:2375"))).expect("sets up the client");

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
        let err = connect(&recipe_with_runner(Some("ssh://user@host")))
            .expect_err("ssh is not supported yet");
        assert!(err.to_string().contains("not supported yet"));
    }
}
