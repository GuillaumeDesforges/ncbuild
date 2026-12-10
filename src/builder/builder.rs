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
    pub async fn build(&self, recipe: &Recipe) -> Result<String> {
        // Hash the inputs before building: the store path is
        // content-addressed, so it must be known before the build runs.
        let build_hash = Store::build_hash(recipe)?;
        let output_path = self.store.output_path(&build_hash, &recipe.name);
        let output_path_str = output_path
            .to_str()
            .ok_or_else(|| anyhow!("output path is not valid UTF-8: {:?}", output_path))?;
        info!("Building {}", recipe.name);
        info!("Output path: {}", output_path_str);

        let mut container_args = Vec::with_capacity(recipe.args.len() + 1);
        container_args.push(recipe.executable.clone());
        container_args.extend(recipe.args.iter().cloned());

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

        let mounts: Vec<Mount> = recipe
            .inputs
            .iter()
            .map(|input| Mount {
                target: Some(input.clone()),
                source: Some(input.clone()),
                typ: Some(MountTypeEnum::BIND),
                read_only: Some(true),
                ..Default::default()
            })
            .collect();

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
