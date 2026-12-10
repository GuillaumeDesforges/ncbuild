mod build;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ncbuild")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build the project
    Build {
        /// Enable debug mode
        #[arg(long)]
        debug: bool,
        /// Keep containers on failure
        #[arg(long)]
        keep_containers: bool,
        /// Store root for build outputs
        ///
        /// Defaults to $NCBUILD_STORE, then $XDG_CACHE_HOME/ncbuild,
        /// then $HOME/.cache/ncbuild.
        #[arg(long)]
        store: Option<String>,
    },
}

pub fn run() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Build {
            debug,
            keep_containers,
            store,
        } => {
            let default_level = if debug { "debug" } else { "info" };
            env_logger::Builder::from_env(
                env_logger::Env::default().default_filter_or(default_level),
            )
            .init();
            build::build_cwd(keep_containers, store.as_deref());
        }
    }
}
