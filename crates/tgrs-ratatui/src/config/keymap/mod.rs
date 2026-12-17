use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{ConfigError, read_toml};

/// The keymap file's name, in tgrs's config directory.
pub const FILE_NAME: &str = "keymap.toml";

/// The default keymap; user files only need the bindings they change.
pub const BUNDLED: &str = include_str!("../../../../../examples/keymap.toml");

/// One binding: a key sequence and the command it runs.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeymapEntry {
    /// The keys, pressed one after another.
    pub keys: Vec<String>,
    /// The command they run, e.g. `chat_list_next`.
    pub command: String,
    /// What the binding does, shown in the command guide.
    pub description: Option<String>,
}

/// A section's bindings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeymapMode {
    /// `keymap = [...]`.
    #[serde(default)]
    pub keymap: Vec<KeymapEntry>,
}

/// Raw contents of `keymap.toml`, one section per UI component.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct KeymapFile {
    /// Bindings usable in every component.
    pub core_window: Option<KeymapMode>,
    /// `[chat_list]`.
    pub chat_list: Option<KeymapMode>,
    /// `[archive_list]`.
    pub archive_list: Option<KeymapMode>,
    /// `[topic_list]`.
    pub topic_list: Option<KeymapMode>,
    /// `[chat]`.
    pub chat: Option<KeymapMode>,
    /// `[prompt]`.
    pub prompt: Option<KeymapMode>,
    /// `[command_guide]`.
    pub command_guide: Option<KeymapMode>,
    /// `[search_overlay]`.
    pub search_overlay: Option<KeymapMode>,
    /// `[message_actions]`.
    pub message_actions: Option<KeymapMode>,
    /// `[file_upload_explorer]`.
    pub file_upload_explorer: Option<KeymapMode>,
    /// `[pinned_messages_popup]`.
    pub pinned_messages_popup: Option<KeymapMode>,
    /// `[picker]`.
    pub picker: Option<KeymapMode>,
    /// `[sticker_picker]`.
    pub sticker_picker: Option<KeymapMode>,
    /// `[chat_actions]`.
    pub chat_actions: Option<KeymapMode>,
    /// `[profile]`.
    pub profile: Option<KeymapMode>,
    /// `[find_chat]`.
    pub find_chat: Option<KeymapMode>,
    /// `[edit_profile]`.
    pub edit_profile: Option<KeymapMode>,
    /// `[report]`.
    pub report: Option<KeymapMode>,
    /// `[blocked_list]`.
    pub blocked_list: Option<KeymapMode>,
    /// `[sessions]`.
    pub sessions: Option<KeymapMode>,
    /// `[forward]`.
    pub forward: Option<KeymapMode>,
    /// `[downloads]`.
    pub downloads: Option<KeymapMode>,
    /// `[storage]`.
    pub storage: Option<KeymapMode>,
    /// `[notification_settings]`.
    pub notification_settings: Option<KeymapMode>,
    /// `[privacy]`.
    pub privacy: Option<KeymapMode>,
    /// `[leader_menu]`.
    pub leader_menu: Option<KeymapMode>,
    /// `[send_as]`.
    pub send_as: Option<KeymapMode>,
}

/// Loads a `keymap.toml` file; a missing file is `Ok(None)`.
pub fn load(path: &Path) -> Result<Option<KeymapFile>, ConfigError> {
    read_toml(path)
}

/// The bundled default keymap.
pub fn bundled() -> KeymapFile {
    toml::from_str(BUNDLED).expect("bundled keymap.toml is valid")
}
