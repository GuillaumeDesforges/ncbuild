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
    /// A remote daemon serving the Docker API over plain HTTP,
    /// as `host:port`.
    Tcp(String),
}

/// Resolve the `runner` field of a recipe to a daemon endpoint.
///
/// Returns `Endpoint::Default` when no runner is configured, preserving
/// the pre-runner behavior. Known runner names map to their conventional
/// socket locations:
///
/// - `docker`: the default connection (`DOCKER_HOST` or `/var/run/docker.sock`)
/// - `orbstack`: `$HOME/.orbstack/run/docker.sock`
/// - `colima`: `$HOME/.colima/default/docker.sock` (the `default` profile)
/// - `colima:<profile>`: `$HOME/.colima/<profile>/docker.sock`
/// - `podman`: `$XDG_RUNTIME_DIR/podman/podman.sock`
/// - `unix:///path/to/socket`: an explicit socket
/// - `tcp://host:port`: a remote daemon over plain HTTP
///
/// Configured sockets are validated to exist so that a misconfigured
/// runner fails before any image is pulled.
pub fn resolve(runner: Option<&str>) -> Result<Endpoint> {
    let home = non_empty_var("HOME");
    let xdg_runtime_dir = non_empty_var("XDG_RUNTIME_DIR");
    resolve_with(runner, home.as_deref().map(Path::new), xdg_runtime_dir.as_deref().map(Path::new))
}

fn non_empty_var(key: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(key).filter(|value| !value.is_empty())
}

fn resolve_with(
    runner: Option<&str>,
    home: Option<&Path>,
    xdg_runtime_dir: Option<&Path>,
) -> Result<Endpoint> {
    let Some(runner) = runner else {
        return Ok(Endpoint::Default);
    };
    let (socket, daemon, running_hint) = match runner {
        "docker" => return Ok(Endpoint::Default),
        "orbstack" => (
            home.ok_or_else(|| anyhow!("HOME is not set: cannot locate the orbstack socket"))?
                .join(".orbstack/run/docker.sock"),
            "OrbStack",
            "is OrbStack running?",
        ),
        "podman" => (
            xdg_runtime_dir
                .ok_or_else(|| anyhow!("XDG_RUNTIME_DIR is not set: cannot locate the podman socket"))?
                .join("podman/podman.sock"),
            "podman",
            "is podman running?",
        ),
        other => {
            if let Some(profile) = colima_profile(other)? {
                let home = home
                    .ok_or_else(|| anyhow!("HOME is not set: cannot locate the colima socket"))?;
                let socket = home.join(format!(".colima/{profile}/docker.sock"));
                let running_hint = format!(
                    "is colima running? start the '{profile}' profile with: colima start -p {profile}"
                );
                validate_socket(&socket, "colima", &running_hint)?;
                return Ok(Endpoint::UnixSocket(socket));
            }
            if let Some(path) = other.strip_prefix("unix://") {
                if !Path::new(path).is_absolute() {
                    return Err(anyhow!(
                        "unix:// runner path must be absolute, got {}: use unix:///full/path/to/socket",
                        other
                    ));
                }
                (PathBuf::from(path), "the configured daemon", "is the configured daemon running?")
            } else if let Some(address) = other.strip_prefix("tcp://") {
                if address.is_empty() {
                    return Err(anyhow!(
                        "tcp:// runner host is empty: use tcp://host:port"
                    ));
                }
                let (host, port) = address.rsplit_once(':').ok_or_else(|| {
                    anyhow!(
                        "tcp:// runner must include a port, got {}: use tcp://host:2375",
                        other
                    )
                })?;
                if host.is_empty() {
                    return Err(anyhow!("tcp:// runner host is empty: use tcp://host:port"));
                }
                if port.contains('/') {
                    return Err(anyhow!(
                        "tcp:// runner must not include a path, got {}: use tcp://host:port",
                        other
                    ));
                }
                // A host containing ':' that is not [..]-wrapped would
                // otherwise be silently split apart: "tcp://fe80::1" would
                // pass as host "fe80:" port "1".
                if host.contains(':') && !(host.starts_with('[') && host.ends_with(']')) {
                    return Err(anyhow!(
                        "tcp:// runner IPv6 host must be bracketed, got {}: use tcp://[::1]:2375",
                        other
                    ));
                }
                let port = port.parse::<u16>().map_err(|_| {
                    anyhow!(
                        "tcp:// runner port '{port}' is not a port number: use tcp://host:2375"
                    )
                })?;
                if port == 0 {
                    return Err(anyhow!(
                        "tcp:// runner port must not be 0, got {}: use tcp://host:2375",
                        other
                    ));
                }
                return Ok(Endpoint::Tcp(address.to_string()));
            } else if other.starts_with("ssh://") {
                return Err(anyhow!(
                    "ssh:// runners are not supported yet: expose the remote daemon over tcp:// instead, e.g. with an SSH tunnel (ssh -L 2375:/var/run/docker.sock user@host)"
                ));
            } else {
                return Err(anyhow!(
                    "unknown runner {}: expected one of docker, orbstack, colima, colima:<profile>, podman, unix:///path/to/socket, or tcp://host:port",
                    other
                ));
            }
        }
    };
    validate_socket(&socket, daemon, running_hint)?;
    Ok(Endpoint::UnixSocket(socket))
}

/// The Colima profile a runner names: plain `colima` selects the `default`
/// profile, `colima:<profile>` the named one. Returns `None` for runners
/// that are not Colima.
///
/// The profile is interpolated into a socket path, so its name must be
/// non-empty and free of path separators (including `.` and `..`).
fn colima_profile(runner: &str) -> Result<Option<&str>> {
    if runner == "colima" {
        return Ok(Some("default"));
    }
    let Some(profile) = runner.strip_prefix("colima:") else {
        return Ok(None);
    };
    if profile.is_empty() || profile.contains('/') || profile == "." || profile == ".." {
        return Err(anyhow!(
            "invalid colima profile {:?}: expected a non-empty profile name without path separators",
            profile
        ));
    }
    Ok(Some(profile))
}

/// Fail early and actionably when the socket is missing or not a socket.
fn validate_socket(path: &Path, daemon: &str, running_hint: &str) -> Result<()> {
    let metadata = std::fs::metadata(path)
        .map_err(|_| anyhow!("{daemon} socket not found at {}: {running_hint}", path.display()))?;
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
    fn relative_unix_socket_path_is_rejected() {
        // The classic two-slash DOCKER_HOST typo would silently resolve
        // against the current working directory.
        let err = resolve_with(Some("unix://var/run/docker.sock"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("must be absolute"));
    }

    #[test]
    fn empty_unix_socket_path_is_rejected() {
        let err = resolve_with(Some("unix://"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("must be absolute"));
    }

    #[test]
    fn colima_profile_maps_to_its_socket() {
        let home = temp_dir_for("colima-profile-home");
        // Simulate $HOME/.colima/work/docker.sock existing.
        std::fs::create_dir_all(home.join(".colima/work")).unwrap();
        let socket = UnixListener::bind(home.join(".colima/work/docker.sock")).unwrap();
        drop(socket);
        assert_eq!(
            resolve_with(Some("colima:work"), Some(&home), None).unwrap(),
            Endpoint::UnixSocket(home.join(".colima/work/docker.sock"))
        );
    }

    #[test]
    fn missing_colima_socket_mentions_profile() {
        let err = resolve_with(Some("colima"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("'default' profile"));
    }

    #[test]
    fn missing_profile_socket_names_the_profile() {
        let home = temp_dir_for("colima-profile-missing");
        let err = resolve_with(Some("colima:work"), Some(&home), None).unwrap_err();
        assert!(err.to_string().contains(".colima/work/docker.sock"));
        assert!(err.to_string().contains("'work' profile"));
        assert!(err.to_string().contains("colima start -p work"));
    }

    #[test]
    fn empty_colima_profile_is_rejected() {
        let err = resolve_with(Some("colima:"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("invalid colima profile"));
    }

    #[test]
    fn colima_profile_with_path_separator_is_rejected() {
        let err = resolve_with(Some("colima:../evil"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("invalid colima profile"));
    }

    #[test]
    fn dotdot_colima_profile_is_rejected() {
        // ".." contains no separator but would escape the .colima directory.
        let err = resolve_with(Some("colima:.."), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("invalid colima profile"));
    }

    #[test]
    fn resolve_without_runner_uses_default() {
        assert_eq!(resolve(None).unwrap(), Endpoint::Default);
    }

    #[test]
    fn resolve_reads_home_from_env() {
        // env::set_var is process-global: serialize env-dependent tests.
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        let home = temp_dir_for("resolve-env");
        std::fs::create_dir_all(home.join(".orbstack/run")).unwrap();
        UnixListener::bind(home.join(".orbstack/run/docker.sock")).unwrap();

        let previous_home = std::env::var_os("HOME");
        unsafe { std::env::set_var("HOME", &home) };
        let result = resolve(Some("orbstack"));
        match previous_home {
            Some(home) => unsafe { std::env::set_var("HOME", home) },
            None => unsafe { std::env::remove_var("HOME") },
        }

        assert_eq!(
            result.unwrap(),
            Endpoint::UnixSocket(home.join(".orbstack/run/docker.sock"))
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
    fn tcp_runner_resolves_to_its_address() {
        assert_eq!(
            resolve_with(Some("tcp://127.0.0.1:2375"), Some(&home()), None).unwrap(),
            Endpoint::Tcp("127.0.0.1:2375".to_string())
        );
    }

    #[test]
    fn tcp_runner_accepts_ipv6_host() {
        assert_eq!(
            resolve_with(Some("tcp://[::1]:2375"), Some(&home()), None).unwrap(),
            Endpoint::Tcp("[::1]:2375".to_string())
        );
    }

    #[test]
    fn tcp_runner_without_port_is_rejected() {
        let err = resolve_with(Some("tcp://build.example.com"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("must include a port"));
        assert!(err.to_string().contains("tcp://build.example.com"));
    }

    #[test]
    fn empty_tcp_runner_is_rejected() {
        let err = resolve_with(Some("tcp://"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("host is empty"));
    }

    #[test]
    fn tcp_runner_without_host_is_rejected() {
        let err = resolve_with(Some("tcp://:2375"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("host is empty"));
    }

    #[test]
    fn tcp_runner_with_invalid_port_is_rejected() {
        let err = resolve_with(Some("tcp://127.0.0.1:https"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("not a port number"));
    }

    #[test]
    fn tcp_runner_with_port_out_of_range_is_rejected() {
        let err = resolve_with(Some("tcp://127.0.0.1:99999"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("not a port number"));
    }

    #[test]
    fn tcp_runner_with_unbracketed_ipv6_is_rejected() {
        // rsplit_once(':') would silently pass "fe80::1" as host "fe80:"
        // port "1", failing much later at the probe.
        let err = resolve_with(Some("tcp://fe80::1"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("bracketed"));
        assert!(err.to_string().contains("tcp://fe80::1"));
        let err = resolve_with(Some("tcp://::1:2375"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("bracketed"));
    }

    #[test]
    fn tcp_runner_with_port_zero_is_rejected() {
        let err = resolve_with(Some("tcp://127.0.0.1:0"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("must not be 0"));
    }

    #[test]
    fn tcp_runner_with_path_is_rejected() {
        // Would otherwise fail as "port '2375/path' is not a port number".
        let err = resolve_with(Some("tcp://127.0.0.1:2375/path"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("must not include a path"));
        assert!(err.to_string().contains("tcp://127.0.0.1:2375/path"));
    }

    #[test]
    fn ssh_runner_is_not_supported_yet() {
        let err = resolve_with(Some("ssh://user@build.example.com"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("not supported yet"));
        assert!(err.to_string().contains("tcp://"));
    }

    #[test]
    fn unknown_scheme_fails_with_known_forms() {
        let err = resolve_with(Some("http://127.0.0.1:2375"), Some(&home()), None).unwrap_err();
        assert!(err.to_string().contains("http://127.0.0.1:2375"));
        assert!(err.to_string().contains("tcp://host:port"));
        assert!(err.to_string().contains("unix:///path/to/socket"));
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
