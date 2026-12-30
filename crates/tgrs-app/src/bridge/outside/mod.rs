//! What other programs open for tgrs, whether somebody is signed in or not: links and tgrs's
//! own files.

use std::path::{Path, PathBuf};

use tgrs_i18n::t;

use super::types::{BackendCommand, BackendEvent, OwnFile};
use crate::{config, media, settings::SharedSettings};

/// Where the files are that tgrs reads its settings from, whether they exist or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnFiles {
    /// `config.toml`.
    pub config: PathBuf,
    /// `theme.toml`.
    pub theme: PathBuf,
}

impl From<&SharedSettings> for OwnFiles {
    fn from(settings: &SharedSettings) -> Self {
        Self {
            config: settings.config_dir.join(config::FILE_NAME),
            theme: settings.theme_file.clone(),
        }
    }
}

impl OwnFiles {
    /// What is to be opened for `file`: the folder where it belongs while there is no such file.
    fn existing(&self, file: OwnFile) -> Option<&Path> {
        let file = match file {
            OwnFile::Config => &self.config,
            OwnFile::Theme => &self.theme,
        };
        let folder = file.parent().filter(|folder| folder.is_dir());
        Some(&**file).filter(|file| file.is_file()).or(folder)
    }

    /// The place of `file`, to tell where to make it.
    fn place(&self, file: OwnFile) -> String {
        let file = match file {
            OwnFile::Config => &self.config,
            OwnFile::Theme => &self.theme,
        };
        file.display().to_string()
    }
}

/// Runs `command` if it only opens something with another program; `None` if it is another.
pub(super) async fn open(command: &BackendCommand, files: &OwnFiles) -> Option<BackendEvent> {
    match command {
        BackendCommand::OpenUrl(target) => Some(link(target).await),
        BackendCommand::OpenOwnFile(file) => Some(own_file(*file, files).await),
        _ => None,
    }
}

/// Opens a link in the default browser; links with unknown schemes are refused.
async fn link(target: &str) -> BackendEvent {
    let Some(url) = media::link_url(target) else {
        return BackendEvent::Status(t!("media-not-a-web-link", target = target), false);
    };
    let opened = media::open_url(&url).await;
    told(&url, opened)
}

async fn own_file(file: OwnFile, files: &OwnFiles) -> BackendEvent {
    let place = files.place(file);
    match files.existing(file) {
        Some(path) => told(&place, media::open_with_default_app(path).await),
        None => told(&place, Err(std::io::ErrorKind::NotFound.into())),
    }
}

/// Tells what came of opening what is called `name`.
fn told(name: &str, opened: std::io::Result<()>) -> BackendEvent {
    match opened {
        Ok(()) => BackendEvent::Status(t!("media-opened", name = name), false),
        Err(e) => {
            let error = e.to_string();
            BackendEvent::Status(t!("media-failed-to-open", name = name, error = error), true)
        }
    }
}

#[cfg(test)]
mod tests;
