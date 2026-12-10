use std::io::Cursor;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use bollard::container::LogOutput;
use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountTypeEnum};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, DownloadFromContainerOptionsBuilder,
    LogsOptionsBuilder, RemoveContainerOptionsBuilder, StartContainerOptions,
    WaitContainerOptionsBuilder,
};
use bollard::Docker;
use futures_util::StreamExt;
use log::{debug, info, warn};

use crate::builder::recipe::Recipe;
use crate::builder::store::Store;

pub struct Builder {
    pub docker: Docker,
    pub store: Store,
    pub keep_containers: bool,
}

impl Builder {
    /// Build `recipe`, resolving its relative inputs against
    /// `project_root`: the recipe file's directory.
    pub async fn build(&self, recipe: &Recipe, project_root: &Path) -> Result<String> {
        // Resolve the inputs before anything else: relative inputs
        // must become absolute host paths before they are hashed and
        // mounted, and an input escaping the project root fails fast,
        // before the image pull.
        let inputs = recipe.resolve_inputs(project_root)?;
        // Hash the inputs before building: the store path is
        // content-addressed, so it must be known before the build runs.
        let build_hash = Store::build_hash(recipe, &inputs)?;
        let output_path = self.store.output_path(&build_hash, &recipe.name);
        let output_path_str = output_path
            .to_str()
            .ok_or_else(|| anyhow!("output path is not valid UTF-8: {:?}", output_path))?;
        info!("Building {}", recipe.name);
        info!("Output path: {}", output_path_str);

        let mut container_args = Vec::with_capacity(recipe.args.len() + 1);
        container_args.push(recipe.executable.clone());
        container_args.extend(recipe.args.iter().cloned());

        // Prepare the mounts before anything expensive: invalid or
        // colliding inputs fail fast, before the image pull.
        let mounts = input_mounts(&inputs)?;

        if self.docker.inspect_image(&recipe.build_docker_image).await.is_ok() {
            debug!("Image {} already present locally", recipe.build_docker_image);
        } else {
            info!("Pulling image {}", recipe.build_docker_image);
            let platform = self.default_platform().await?;
            let mut pull_stream = self.docker.create_image(
                Some(
                    CreateImageOptionsBuilder::new()
                        .from_image(&recipe.build_docker_image)
                        .platform(&platform)
                        .build(),
                ),
                None,
                None,
            );
            while let Some(msg) = pull_stream.next().await {
                let msg = msg.context("failed to pull image")?;
                if let Some(status) = msg.status {
                    eprintln!("{}", status);
                }
            }
        }

        let container_name = format!("ncbuild-{}", build_hash);
        let created = self
            .docker
            .create_container(
                Some(CreateContainerOptionsBuilder::new().name(&container_name).build()),
                ContainerCreateBody {
                    image: Some(recipe.build_docker_image.clone()),
                    cmd: Some(container_args),
                    env: Some(vec![format!("out={}", output_path_str)]),
                    attach_stdout: Some(true),
                    attach_stderr: Some(true),
                    host_config: Some(HostConfig {
                        mounts: Some(mounts),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await
            .with_context(|| format!("failed to create container {}", container_name))?;
        debug!("Created container {}", created.id);

        let result = self
            .run_container(&container_name, &created.id, &output_path)
            .await;

        if result.is_err() && self.keep_containers {
            warn!("Keeping container {}", created.id);
        } else {
            debug!("Removing container");
            if let Err(err) = self
                .docker
                .remove_container(
                    container_name.as_str(),
                    Some(RemoveContainerOptionsBuilder::new().force(true).build()),
                )
                .await
            {
                warn!("Failed to remove container {}: {}", created.id, err);
            }
        }

        result.map(|_| output_path_str.to_string())
    }

    /// The `platform` parameter of the image pull API must be an explicit
    /// non-empty value: an empty platform makes the daemon resolve every
    /// platform of the manifest list.
    async fn default_platform(&self) -> Result<String> {
        let version = self
            .docker
            .version()
            .await
            .context("failed to read Docker version")?;
        let os = version.os.unwrap_or_else(|| "linux".to_string());
        let arch = version.arch.unwrap_or_else(|| "amd64".to_string());
        Ok(format!("{}/{}", os, arch))
    }

    async fn run_container(
        &self,
        container_name: &str,
        container_id: &str,
        output_path: &Path,
    ) -> Result<()> {
        self.docker
            .start_container(container_name, None::<StartContainerOptions>)
            .await
            .with_context(|| format!("failed to start container {}", container_id))?;

        let mut wait_stream = self.docker.wait_container(
            container_name,
            Some(WaitContainerOptionsBuilder::new().condition("not-running").build()),
        );
        let response = wait_stream
            .next()
            .await
            .ok_or_else(|| anyhow!("container wait stream ended unexpectedly"))??;
        if response.status_code != 0 {
            return Err(anyhow!(
                "Container exited with status {}",
                response.status_code
            ));
        }

        self.print_container_logs(container_name).await;

        // Copy the output from the container to the host's store.
        let mut download_stream = self.docker.download_from_container(
            container_name,
            Some(
                DownloadFromContainerOptionsBuilder::new()
                    .path(output_path.to_str().expect("output path is valid UTF-8"))
                    .build(),
            ),
        );
        let mut tar_bytes = Vec::new();
        while let Some(chunk) = download_stream.next().await {
            tar_bytes.extend_from_slice(&chunk.context("failed to download output")?);
        }

        std::fs::create_dir_all(self.store.store_path())
            .with_context(|| format!("failed to create {}", self.store.store_path()))?;

        // The same store path now implies the same recipe and input
        // contents, so a rebuild overwrites it: remove whatever a
        // previous build left there so no stale file survives in the
        // path. The output is always a directory, but a stray file at
        // the same path would make the extraction fail confusingly,
        // so remove it too.
        if output_path.is_dir() {
            std::fs::remove_dir_all(output_path)
                .with_context(|| format!("failed to remove the previous output {:?}", output_path))?;
        } else if output_path.exists() {
            std::fs::remove_file(output_path)
                .with_context(|| format!("failed to remove the previous output {:?}", output_path))?;
        }
        extract_tar_to(&tar_bytes, output_path)
    }

    async fn print_container_logs(&self, container_name: &str) {
        let mut logs_stream = self.docker.logs(
            container_name,
            Some(
                LogsOptionsBuilder::new()
                    .stdout(true)
                    .stderr(true)
                    .tail("all")
                    .build(),
            ),
        );
        while let Some(msg) = logs_stream.next().await {
            match msg {
                Ok(LogOutput::StdOut { message }) => {
                    print!("{}", String::from_utf8_lossy(&message));
                }
                Ok(LogOutput::StdErr { message }) => {
                    eprint!("{}", String::from_utf8_lossy(&message));
                }
                Ok(_) => {}
                Err(err) => warn!("Failed to read container logs: {}", err),
            }
        }
    }
}

/// Inputs are mounted under this directory inside the build container,
/// so builds see a fixed layout regardless of the host directory
/// structure.
const CONTAINER_STORE: &str = "/ncbuild/store";

/// The path an input is mounted at inside the container: its flat name
/// under the container store, e.g. `/home/me/data/frames` mounts at
/// `/ncbuild/store/frames`. Store-path inputs (outputs of other
/// recipes) use the same flat-name scheme.
fn input_mount_target(input: &str) -> Result<String> {
    let name = Path::new(input).file_name().ok_or_else(|| {
        anyhow!("input {input:?} cannot be mounted under {CONTAINER_STORE}: inputs must be non-empty paths with a file name")
    })?;
    Ok(format!("{CONTAINER_STORE}/{}", name.to_string_lossy()))
}

/// Bind-mount each input, read-only, under the container store.
/// Inputs listed twice are mounted once; two different inputs with
/// the same name are rejected, as they would collide on one target.
fn input_mounts(inputs: &[String]) -> Result<Vec<Mount>> {
    let mut mounts: Vec<Mount> = Vec::with_capacity(inputs.len());
    for input in inputs {
        if mounts
            .iter()
            .any(|mount| mount.source.as_deref() == Some(input.as_str()))
        {
            debug!("Input {} listed twice, mounting it once", input);
            continue;
        }
        let target = input_mount_target(input)?;
        if let Some(existing) = mounts
            .iter()
            .find(|mount| mount.target.as_deref() == Some(target.as_str()))
        {
            return Err(anyhow!(
                "inputs {} and {} would both mount at {target}: inputs mount by name under {CONTAINER_STORE}, so same-named inputs must be renamed",
                existing.source.as_deref().unwrap_or_default(),
                input
            ));
        }
        debug!("Mounting input {} at {}", input, target);
        mounts.push(Mount {
            target: Some(target),
            source: Some(input.clone()),
            typ: Some(MountTypeEnum::BIND),
            read_only: Some(true),
            ..Default::default()
        });
    }
    Ok(mounts)
}

/// Extract a tar archive as returned by the Docker API into `dest`.
/// The archive members are prefixed with the basename of the requested
/// path, which is stripped so the content lands directly in `dest`.
fn extract_tar_to(tar_bytes: &[u8], dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest).with_context(|| format!("failed to create {:?}", dest))?;
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        if path.to_str() == Some("pax_global_header") {
            continue;
        }
        let relative: PathBuf = path.components().skip(1).collect();
        if relative.as_os_str().is_empty() {
            // The root directory entry of the archive.
            continue;
        }
        let destination = dest.join(&relative);
        entry
            .unpack(&destination)
            .with_context(|| format!("failed to extract {:?}", relative))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn input_mount_target_uses_the_flat_name() {
        assert_eq!(
            input_mount_target("/home/me/data/frames").unwrap(),
            "/ncbuild/store/frames"
        );
        assert_eq!(
            input_mount_target("/etc/ncbuild.conf").unwrap(),
            "/ncbuild/store/ncbuild.conf"
        );
    }

    #[test]
    fn input_mount_target_strips_trailing_slashes() {
        assert_eq!(
            input_mount_target("/home/me/data/frames/").unwrap(),
            "/ncbuild/store/frames"
        );
    }

    #[test]
    fn input_mount_target_rejects_paths_without_a_file_name() {
        for input in ["", "/", "/data/.."] {
            let err = input_mount_target(input).expect_err("no name to mount under");
            assert!(
                err.to_string().contains("must be non-empty paths with a file name"),
                "unexpected error for {input:?}: {err}"
            );
        }
    }

    #[test]
    fn input_mounts_bind_read_only_under_the_container_store() {
        let mounts = input_mounts(&inputs(&["/home/me/data/frames", "/tmp/a.txt"]))
            .expect("distinct inputs mount");
        assert_eq!(mounts.len(), 2);
        assert_eq!(mounts[0].target.as_deref(), Some("/ncbuild/store/frames"));
        assert_eq!(mounts[0].source.as_deref(), Some("/home/me/data/frames"));
        assert_eq!(mounts[0].typ, Some(MountTypeEnum::BIND));
        assert_eq!(mounts[0].read_only, Some(true));
        assert_eq!(mounts[1].target.as_deref(), Some("/ncbuild/store/a.txt"));
        assert_eq!(mounts[1].read_only, Some(true));
    }

    #[test]
    fn recipe_without_inputs_has_no_mounts() {
        let mounts = input_mounts(&inputs(&[])).expect("no inputs to collide");
        assert!(mounts.is_empty());
    }

    #[test]
    fn same_named_inputs_are_rejected() {
        let err = input_mounts(&inputs(&["/a/src", "/b/src"]))
            .expect_err("same-named inputs collide");
        assert!(err.to_string().contains("/ncbuild/store/src"));
        assert!(err.to_string().contains("/a/src"));
        assert!(err.to_string().contains("/b/src"));
    }

    #[test]
    fn inputs_listed_twice_are_mounted_once() {
        let mounts = input_mounts(&inputs(&["/a/src", "/a/src", "/b/lib"]))
            .expect("exact duplicates are deduped");
        assert_eq!(mounts.len(), 2);
        assert_eq!(mounts[0].source.as_deref(), Some("/a/src"));
        assert_eq!(mounts[1].source.as_deref(), Some("/b/lib"));
    }
}
