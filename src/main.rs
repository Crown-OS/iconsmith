mod cli;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use iconsmith::app::{self, starter_document};
use iconsmith::open::open;
use iconsmith::render::HICOLOR_SIZES;

#[derive(Parser)]
#[command(version, about = "Compose layered glass icons for CrownOS")]
struct Arguments {
    #[command(subcommand)]
    command: Option<Command>,
    /// A `.icon` bundle or an SVG glyph to open in the editor.
    path: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Style SVG glyphs, or render `.icon` bundles, into a hicolor icon theme.
    Build {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Theme root, e.g. `~/.local/share/icons/hicolor`.
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, value_delimiter = ',', default_values_t = HICOLOR_SIZES)]
        sizes: Vec<u32>,
        /// Also save an editable bundle for every styled glyph under `<output>/bundles`.
        #[arg(long)]
        bundles: bool,
    },
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    match arguments.command {
        Some(Command::Build {
            inputs,
            output,
            sizes,
            bundles,
        }) => cli::build(&inputs, &output, &sizes, bundles),
        None => edit(arguments.path.as_deref()),
    }
}

fn edit(path: Option<&std::path::Path>) -> Result<()> {
    let (document, bundle) = match path {
        Some(path) => {
            let opened = open(path).with_context(|| format!("cannot open {}", path.display()))?;
            (opened.document, opened.bundle)
        }
        None => (starter_document()?, None),
    };
    Ok(app::run(document, bundle)?)
}
