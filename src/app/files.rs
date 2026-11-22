//! Portal dialogs and disk I/O, awaited off the UI thread.

use std::path::PathBuf;
use std::sync::Arc;

use rfd::AsyncFileDialog;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::spawn_blocking;

use crate::bundle;
use crate::document::Document;
use crate::import::Part;
use crate::open::{Opened, import_layers, open};
use crate::render::{HICOLOR_SIZES, export_theme};

pub enum FileCommand {
    Open,
    Import,
    Save {
        document: Arc<Document>,
        path: Option<PathBuf>,
    },
    Export {
        document: Arc<Document>,
    },
}

#[derive(Debug)]
pub enum FileEvent {
    Opened(Opened),
    Imported { name: String, parts: Vec<Part> },
    Saved(PathBuf),
    Exported { directory: PathBuf, files: usize },
    Failed(String),
    Cancelled,
}

pub async fn run(events: UnboundedSender<FileEvent>, mut commands: UnboundedReceiver<FileCommand>) {
    while let Some(command) = commands.recv().await {
        let event = handle(command).await.unwrap_or(FileEvent::Cancelled);
        if events.send(event).is_err() {
            return;
        }
    }
}

/// `None` when the user cancelled the dialog.
async fn handle(command: FileCommand) -> Option<FileEvent> {
    Some(match command {
        FileCommand::Open => {
            let path = AsyncFileDialog::new()
                .set_title("Open Icon")
                .add_filter("Icons and SVG glyphs", &["ron", "svg"])
                .pick_file()
                .await?
                .path()
                .to_owned();
            blocking(move || {
                open(&path)
                    .map(FileEvent::Opened)
                    .map_err(|error| error.to_string())
            })
            .await
        }
        FileCommand::Import => {
            let path = AsyncFileDialog::new()
                .set_title("Add Layers from SVG")
                .add_filter("SVG", &["svg"])
                .pick_file()
                .await?
                .path()
                .to_owned();
            blocking(move || {
                import_layers(&path)
                    .map(|(name, parts)| FileEvent::Imported { name, parts })
                    .map_err(|error| error.to_string())
            })
            .await
        }
        FileCommand::Save { document, path } => {
            let path = match path {
                Some(path) => path,
                None => AsyncFileDialog::new()
                    .set_title("Save Icon")
                    .set_file_name(format!("{}.{}", document.name, bundle::EXTENSION))
                    .save_file()
                    .await?
                    .path()
                    .with_extension(bundle::EXTENSION),
            };
            blocking(move || {
                bundle::save(&document, &path).map_err(|error| error.to_string())?;
                Ok(FileEvent::Saved(path))
            })
            .await
        }
        FileCommand::Export { document } => {
            let directory = AsyncFileDialog::new()
                .set_title("Export Icon Theme Folder")
                .pick_folder()
                .await?
                .path()
                .to_owned();
            blocking(move || {
                let files = export_theme(&document, &directory, &HICOLOR_SIZES)
                    .map_err(|error| error.to_string())?
                    .len();
                Ok(FileEvent::Exported { directory, files })
            })
            .await
        }
    })
}

async fn blocking(work: impl FnOnce() -> Result<FileEvent, String> + Send + 'static) -> FileEvent {
    match spawn_blocking(work).await {
        Ok(Ok(event)) => event,
        Ok(Err(message)) => FileEvent::Failed(message),
        Err(error) => FileEvent::Failed(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;
    use crate::app::starter::starter_document;

    #[tokio::test(flavor = "multi_thread")]
    async fn saving_to_a_known_path_writes_the_bundle_without_a_dialog() {
        let path =
            std::env::temp_dir().join(format!("iconsmith-files-{}.icon", std::process::id()));
        let document = starter_document().expect("builds");
        let (command_sender, command_receiver) = unbounded_channel();
        let (event_sender, mut event_receiver) = unbounded_channel();
        command_sender
            .send(FileCommand::Save {
                document: Arc::new(document.clone()),
                path: Some(path.clone()),
            })
            .ok();
        drop(command_sender);
        run(event_sender, command_receiver).await;
        assert!(
            matches!(event_receiver.recv().await, Some(FileEvent::Saved(saved)) if saved == path)
        );
        assert_eq!(bundle::load(&path).expect("loads"), document);
        std::fs::remove_dir_all(&path).ok();
    }
}
