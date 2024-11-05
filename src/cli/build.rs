use anyhow::{Context, Result};
use bollard::Docker;
use std::process::exit;

use crate::builder::builder::Builder;
use crate::builder::recipe::Recipe;
use crate::builder::store::Store;

const RECIPE_FILENAME: &str = "ncbuild.json";
const STORE_PATH: &str = "/tmp/ncbuild/";

pub fn build_cwd(keep_containers: bool) {
    if let Err(err) = build_cwd_inner(keep_containers) {
        eprintln!("{:?}", err);
        exit(1);
    }
}

fn build_cwd_inner(keep_containers: bool) -> Result<()> {
    let recipe = Recipe::from_file(RECIPE_FILENAME)?;

    let docker = Docker::connect_with_defaults().context("failed to connect to Docker")?;

    let builder = Builder {
        store: Store {
            store_path: STORE_PATH.to_string(),
        },
        docker,
        keep_containers,
    };

    let output_path = tokio::runtime::Runtime::new()?.block_on(builder.build(&recipe))?;

    println!("{}", output_path);
    Ok(())
}
