use anyhow::{Context, Result};
use bollard::Docker;
use bollard::query_parameters::CreateImageOptionsBuilder;
use futures_util::StreamExt;
use std::process::exit;

use crate::builder::builder::Builder;
use crate::builder::recipe::Recipe;
use crate::builder::store::Store;

const RECIPE_FILENAME: &str = "ncbuild.json";
const STORE_PATH: &str = "/tmp/ncbuild/";
const BUILD_IMAGE: &str = "bitnami/minideb";

pub fn build_cwd() {
    if let Err(err) = build_cwd_inner() {
        eprintln!("{:?}", err);
        exit(1);
    }
}

fn build_cwd_inner() -> Result<()> {
    let recipe = Recipe::from_file(RECIPE_FILENAME)?;

    let docker = Docker::connect_with_defaults().context("failed to connect to Docker")?;

    let runtime = tokio::runtime::Runtime::new()?;

    runtime.block_on(pull_image(&docker, BUILD_IMAGE))?;

    let builder = Builder {
        store: Store {
            store_path: STORE_PATH.to_string(),
        },
        docker,
        builder_image: BUILD_IMAGE.to_string(),
        keep_containers: false,
    };

    let output_path = runtime.block_on(builder.build(&recipe))?;

    println!("{}", output_path);
    Ok(())
}

async fn pull_image(docker: &Docker, image: &str) -> Result<()> {
    let mut pull_stream = docker.create_image(
        Some(CreateImageOptionsBuilder::new().from_image(image).build()),
        None,
        None,
    );
    while let Some(msg) = pull_stream.next().await {
        let msg = msg.context("failed to pull image")?;
        if let Some(status) = msg.status {
            eprintln!("{}", status);
        }
    }
    Ok(())
}
