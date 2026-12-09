use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

/// The daemon endpoint a build connects to.
#[derive(Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// The default Docker connection: whatever `DOCKER_HOST` resolves to,
    /// otherwise the local Docker socket.
    Default,
    /// A local unix socket serving the Docker API.
    UnixSocket(PathBuf),
}

/// Resolve the `runner` field of a recipe to a daemon endpoint.
///
/// Returns `Endpoint::Default` when no runner is configured, preserving
/// the pre-runner behavior. Known runner names map to their conventional
/// socket locations:
///
/// - `docker`: the default connection (`DOCKER_HOST` or `/var/run/docker.sock`)
/// - `orbstack`: `$HOME/.orbstack/run/docker.sock`
/// - `colima`: `$HOME/.colima/default/docker.sock` (the `default` context)
/// - `podman`: `$XDG_RUNTIME_DIR/podman/podman.sock`
/// - `unix:///path/to/socket`: an explicit socket
///
/// Configured sockets are validated to exist so that a misconfigured
/// runner fails before any image is pulled.
pub fn resolve(runner: Option<&str>) -> Result<Endpoint> {
    let home = std::env::var_os("HOME");
    let xdg_runtime_dir = std::env::var_os("XDG_RUNTIME_DIR");
    resolve_with(runner, home.as_deref().map(Path::new), xdg_runtime_dir.as_deref().map(Path::new))
}

fn resolve_with(
    runner: Option<&str>,
    home: Option<&Path>,
    xdg_runtime_dir: Option<&Path>,
) -> Result<Endpoint> {
    let Some(runner) = runner else {
        return Ok(Endpoint::Default);
    };
    let (socket, daemon) = match runner {
        "docker" => return Ok(Endpoint::Default),
        "orbstack" => (
            home.ok_or_else(|| anyhow!("HOME is not set: cannot locate the orbstack socket"))?
                .join(".orbstack/run/docker.sock"),
            "OrbStack",
        ),
        "colima" => (
            home.ok_or_else(|| anyhow!("HOME is not set: cannot locate the colima socket"))?
                .join(".colima/default/docker.sock"),
            "colima",
        ),
        "podman" => (
            xdg_runtime_dir
                .ok_or_else(|| anyhow!("XDG_RUNTIME_DIR is not set: cannot locate the podman socket"))?
                .join("podman/podman.sock"),
            "podman",
        ),
        other => {
            if let Some(path) = other.strip_prefix("unix://") {
                (PathBuf::from(path), "the configured daemon")
            } else {
                return Err(anyhow!(
                    "unknown runner {}: expected one of docker, orbstack, colima, podman, or unix:///path/to/socket",
                    other
                ));
            }
        }
    };
    validate_socket(&socket, daemon)?;
    Ok(Endpoint::UnixSocket(socket))
}

/// Fail early and actionably when the socket is missing or not a socket.
fn validate_socket(path: &Path, daemon: &str) -> Result<()> {
    let metadata = std::fs::metadata(path)
        .map_err(|_| anyhow!("{daemon} socket not found at {}: is {daemon} running?", path.display()))?;
    if !metadata.file_type().is_socket() {
        return Err(anyhow!(
            "{} is not a unix socket: check the runner configuration",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    /// Create a fresh temp directory for one test.
    fn temp_dir_for(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ncbuild-runner-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("failed to create test dir");
        dir
    }

    /// Bind a real unix socket in a fresh temp directory and return its path.
    fn temp_socket(tag: &str) -> PathBuf {
        let dir = temp_dir_for(tag);
        let path = dir.join(format!("{tag}.sock"));
        UnixListener::bind(&path).expect("failed to bind test socket");
        path
    }

    fn home() -> PathBuf {
        PathBuf::from("/home/tester")
    }

    #[test]
    fn no_runner_uses_default() {
        assert_eq!(resolve_with(None, Some(&home()), None).unwrap(), Endpoint::Default);
    }

    #[test]
    fn docker_uses_default() {
        assert_eq!(
            resolve_with(Some("docker"), Some(&home()), None).unwrap(),
            Endpoint::Default
        );
    }

    #[test]
    fn orbstack_maps_to_its_socket() {
        let home = temp_dir_for("orbstack-home");
        // Simulate $HOME/.orbstack/run/docker.sock existing.
        std::fs::create_dir_all(home.join(".orbstack/run")).unwrap();
        let socket = UnixListener::bind(home.join(".orbstack/run/docker.sock")).unwrap();
        drop(socket);
        assert_eq!(
            resolve_with(Some("orbstack"), Some(&home), None).unwrap(),
            Endpoint::UnixSocket(home.join(".orbstack/run/docker.sock"))
        );
    }

    #[test]
    fn colima_maps_to_default_context_socket() {
        let home = temp_dir_for("colima-home");
        std::fs::create_dir_all(home.join(".colima/default")).unwrap();
        let socket = UnixListener::bind(home.join(".colima/default/docker.sock")).unwrap();
        drop(socket);
        assert_eq!(
            resolve_with(Some("colima"), Some(&home), None).unwrap(),
            Endpoint::UnixSocket(home.join(".colima/default/docker.sock"))
        );
    }

    #[test]
    fn podman_maps_to_xdg_socket() {
        let xdg = temp_dir_for("podman-xdg");
        std::fs::create_dir_all(xdg.join("podman")).unwrap();
        let socket = UnixListener::bind(xdg.join("podman/podman.sock")).unwrap();
        drop(socket);
        assert_eq!(
            resolve_with(Some("podman"), None, Some(&xdg)).unwrap(),
            Endpoint::UnixSocket(xdg.join("podman/podman.sock"))
        );
    }

    #[test]
    fn podman_without_xdg_runtime_dir_fails() {
        let err = resolve_with(Some("podman"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("XDG_RUNTIME_DIR"));
    }

    #[test]
    fn missing_home_fails() {
        let err = resolve_with(Some("orbstack"), None, None).unwrap_err();
        assert!(err.to_string().contains("HOME"));
    }

    #[test]
    fn unknown_runner_fails_with_known_names() {
        let err = resolve_with(Some("nerdctl"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("nerdctl"));
        assert!(err.to_string().contains("orbstack"));
    }

    #[test]
    fn explicit_unix_socket_is_accepted() {
        let socket = temp_socket("explicit");
        let runner = format!("unix://{}", socket.display());
        assert_eq!(
            resolve_with(Some(&runner), Some(&home()), None).unwrap(),
            Endpoint::UnixSocket(socket)
        );
    }

    #[test]
    fn missing_explicit_socket_fails() {
        let err = resolve_with(
            Some("unix:///nonexistent/ncbuild-test/socket.sock"),
            Some(&home()),
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("not found"));
        assert!(err.to_string().contains("running"));
    }

    #[test]
    fn regular_file_is_rejected() {
        let file = temp_socket("regular").with_file_name("regular.file");
        std::fs::write(&file, b"not a socket").unwrap();
        let runner = format!("unix://{}", file.display());
        let err = resolve_with(Some(&runner), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("not a unix socket"));
    }
}
