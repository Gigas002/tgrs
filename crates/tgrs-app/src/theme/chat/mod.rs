//! `[chat]`: what the chats show.

use super::{MAX_SIZE, reader::Reader};

#[cfg(test)]
mod tests;

/// `[chat]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chat {
    /// Pictures of people and chats.
    pub avatars: bool,
    /// Less space around things.
    pub compact: bool,
    /// The widest a picture in a message gets, in logical pixels.
    pub media_max_width: f32,
    /// Where pictures are in a bubble.
    pub media: MediaPlace,
    /// Where the pictures of an album are.
    pub albums: Albums,
    /// Subtle tails / sharpened corner on the last bubble of a group.
    pub bubble_tails: bool,
    /// What such a tail looks like.
    pub tail_shape: TailShape,
    /// Consecutive messages from one sender within this many seconds group together (0 = off).
    pub group_window_secs: i32,
    /// How days are written.
    pub dates: Dates,
    /// The letters in a picture without a photo.
    pub initials: Initials,
    /// The colors of people and chats.
    pub peer_colors: PeerColors,
    /// Where a message tells who it is from.
    pub sender_names: SenderNames,
    /// How the status of the other side of a chat begins.
    pub statuses: Statuses,
    /// Where the time of a message is.
    pub time: Time,
    /// A bubble is as wide as the longest line in it.
    pub fit_text: bool,
    /// How links are drawn, besides their color.
    pub links: Links,
    /// The first link of a message without a preview is there once more, under the text.
    pub link_row: bool,
    /// Behind quotes, replies and previews.
    pub quotes: Quotes,
    /// What is in the place of hidden text.
    pub spoilers: Spoilers,
    /// What reactions look like.
    pub reactions: Reactions,
    /// What the strip of pinned messages tells.
    pub pinned: PinnedStrip,
    /// How long something takes and how large it is.
    pub amounts: Amounts,
    /// What files, songs and voice messages look like.
    pub files: Files,
    /// Where it is seen how much of a file is loaded.
    pub loading: Loading,
    /// What stands for a picture until it is loaded.
    pub previews: Previews,
    /// What has no bubble.
    pub bare: Bare,
    /// When the time on a picture is seen.
    pub picture_time: PictureTime,
    /// Where the buttons of bots are.
    pub bot_buttons: BotButtons,
    /// The buttons over the corner of the messages.
    pub corner_buttons: CornerButtons,
    /// The buttons beside a message.
    pub beside: Beside,
    /// How selected messages are told from the others.
    pub selection: Selection,
    /// What the buttons for them look like.
    pub selection_bar: SelectionBar,
}

/// How selected messages are told from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Selection {
    /// By the color behind the row of each.
    #[default]
    Rows,
    /// By the color of the bubble and what is in it, and by a mark at the right of each message.
    Bubbles,
}

const SELECTIONS: [(&str, Selection); 2] =
    [("rows", Selection::Rows), ("bubbles", Selection::Bubbles)];

/// What the buttons for the selected messages look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionBar {
    /// As others, with how many are selected among what they say.
    #[default]
    Chips,
    /// In the accent color, with that number beside their capitals. Copying is left to `Ctrl+C`.
    Filled,
}

const SELECTION_BARS: [(&str, SelectionBar); 2] = [
    ("chips", SelectionBar::Chips),
    ("filled", SelectionBar::Filled),
];

/// Where the buttons of bots are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotButtons {
    /// Small ones, as others: in the bubble of a message, and over the text to send.
    #[default]
    Chips,
    /// Rows of them from side to side: under the bubble, and under the text to send.
    Wide,
}

const BOT_BUTTONS: [(&str, BotButtons); 2] =
    [("chips", BotButtons::Chips), ("wide", BotButtons::Wide)];

/// What the buttons over the corner of the messages look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CornerButtons {
    /// An arrow and signs, with how many are unread in the corner of the button.
    #[default]
    Signs,
    /// Icons in thin lines, with that at the middle of its top.
    Icons,
}

const CORNER_BUTTONS: [(&str, CornerButtons); 2] = [
    ("signs", CornerButtons::Signs),
    ("icons", CornerButtons::Icons),
];

/// The buttons beside a message, for what its menu does, too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Beside {
    /// To forward a post of a channel.
    pub share: bool,
    /// To reply, at the upper corner of a message of somebody else in a group, while the pointer
    /// is over it.
    pub reply: bool,
    /// To react, at its lower corner then.
    pub react: bool,
}

impl Beside {
    /// Those of `names`; `None` if something else is in them.
    fn new(names: &[String]) -> Option<Self> {
        let mut beside = Self::default();
        for name in names {
            match name.as_str() {
                "share" => beside.share = true,
                "reply" => beside.reply = true,
                "react" => beside.react = true,
                _ => return None,
            }
        }
        Some(beside)
    }
}

/// What has no bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bare {
    /// Stickers, with the time under them.
    #[default]
    Stickers,
    /// Larger stickers, round video messages and a few emoji: with the time at their corner.
    Floating,
}

const BARE: [(&str, Bare); 2] = [("stickers", Bare::Stickers), ("floating", Bare::Floating)];

/// What files, songs and voice messages look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Files {
    /// A strip with a button, and what they are among the text.
    #[default]
    Strip,
    /// A circle with an icon, and beside it what they are called and how large they are.
    Circle,
}

const FILES: [(&str, Files); 2] = [("strip", Files::Strip), ("circle", Files::Circle)];

/// Where it is seen how much of a file or a picture is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Loading {
    /// In the list of downloads.
    #[default]
    List,
    /// In its message, too: in numbers, and by a ring around a cross. A press stops it.
    Ring,
}

const LOADING: [(&str, Loading); 2] = [("list", Loading::List), ("ring", Loading::Ring)];

/// What stands for a picture until it is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Previews {
    /// The tiny one that came with it.
    #[default]
    Plain,
    /// That, blurred.
    Blurred,
}

const PREVIEWS: [(&str, Previews); 2] =
    [("plain", Previews::Plain), ("blurred", Previews::Blurred)];

/// When the time of a message is seen that is on its picture, or beside that if it has no bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureTime {
    /// Always.
    #[default]
    Always,
    /// While the pointer is over the message, and always for the last of a chat that is the
    /// user's own.
    Pointed,
}

const PICTURE_TIMES: [(&str, PictureTime); 2] = [
    ("always", PictureTime::Always),
    ("pointed", PictureTime::Pointed),
];

/// How long something takes and how large it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Amounts {
    /// `0:12` and `1.2 MiB`.
    #[default]
    Short,
    /// `00:12` and `1.2 MB`, which are the same.
    Long,
}

const AMOUNTS: [(&str, Amounts); 2] = [("short", Amounts::Short), ("long", Amounts::Long)];

/// What the strip of pinned messages tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PinnedStrip {
    /// The number of the shown one, from the newest on.
    #[default]
    Numbered,
    /// How many there are, by the parts of its bar, and the number from the oldest on; one alone
    /// can be hidden.
    Parts,
}

const PINNED: [(&str, PinnedStrip); 2] = [
    ("numbered", PinnedStrip::Numbered),
    ("parts", PinnedStrip::Parts),
];

/// Where pictures are in a bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaPlace {
    /// With space around them, as the text.
    #[default]
    Inside,
    /// From one edge of it to the other, with the time on them.
    Edges,
}

const MEDIA: [(&str, MediaPlace); 2] =
    [("inside", MediaPlace::Inside), ("edges", MediaPlace::Edges)];

/// Where the pictures of an album are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Albums {
    /// In rows, with as many in each as there are pictures for it.
    #[default]
    Rows,
    /// Beside or under each other, so that as little as possible is cut off of them.
    Mosaic,
}

const ALBUMS: [(&str, Albums); 2] = [("rows", Albums::Rows), ("mosaic", Albums::Mosaic)];

/// What reactions look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reactions {
    /// Small buttons, as others.
    #[default]
    Chips,
    /// Larger emoji on pills in the colors of the message.
    Pills,
}

const REACTIONS: [(&str, Reactions); 2] =
    [("chips", Reactions::Chips), ("pills", Reactions::Pills)];

/// What is in the place of hidden text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spoilers {
    /// A bar.
    #[default]
    Bar,
    /// A cloud of dots that move, in the color of the text.
    Dust,
}

const SPOILERS: [(&str, Spoilers); 2] = [("bar", Spoilers::Bar), ("dust", Spoilers::Dust)];

/// How links are drawn, besides their color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Links {
    /// With a line under them.
    #[default]
    Underlined,
    /// As other text.
    Plain,
}

const LINKS: [(&str, Links); 2] = [("underlined", Links::Underlined), ("plain", Links::Plain)];

/// Behind quotes, replies and previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quotes {
    /// The same color everywhere.
    #[default]
    Plain,
    /// That of the bar beside it, which is that of who a reply is to.
    Colored,
}

const QUOTES: [(&str, Quotes); 2] = [("plain", Quotes::Plain), ("colored", Quotes::Colored)];

/// What the tail of a bubble looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TailShape {
    /// A corner less round than the others.
    #[default]
    Corner,
    /// A curved tip that stands out of the bubble.
    Curve,
}

const TAIL_SHAPES: [(&str, TailShape); 2] =
    [("corner", TailShape::Corner), ("curve", TailShape::Curve)];

/// Where the time of a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Time {
    /// Under its text.
    #[default]
    Below,
    /// At the end of the last line, if there is room.
    Inline,
}

const TIMES: [(&str, Time); 2] = [("below", Time::Below), ("inline", Time::Inline)];

/// Where a message tells who it is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SenderNames {
    /// In every chat.
    #[default]
    Always,
    /// Only where more than one can be meant.
    Groups,
}

const SENDER_NAMES: [(&str, SenderNames); 2] = [
    ("always", SenderNames::Always),
    ("groups", SenderNames::Groups),
];

/// How the status of the other side of a chat begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Statuses {
    /// With a capital: `Online`.
    #[default]
    Capital,
    /// Without: `online`.
    Small,
}

const STATUSES: [(&str, Statuses); 2] =
    [("capital", Statuses::Capital), ("small", Statuses::Small)];

/// How days are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dates {
    /// `Dec 29, 2026` or `Today`, and `2026-12-29` in lists.
    #[default]
    Short,
    /// `December 29`, with its year when that is another one, and `29.12.26` in lists; there,
    /// yesterday's messages have a time as well while they are new.
    Long,
}

const DATES: [(&str, Dates); 2] = [("short", Dates::Short), ("long", Dates::Long)];

/// The letters in a picture without a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Initials {
    /// Of the first two words.
    #[default]
    FirstTwo,
    /// Of the first word and the last.
    FirstAndLast,
}

const INITIALS: [(&str, Initials); 2] = [
    ("first_two", Initials::FirstTwo),
    ("first_and_last", Initials::FirstAndLast),
];

/// The most colors of people and chats: as many as the tokens `peer` have.
const PEERS: usize = 8;

/// Which of the colors `peer` of the tokens people and chats have, by their ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerColors {
    numbers: [u8; PEERS],
    count: usize,
}

impl PeerColors {
    /// The numbers of the tokens, from 1: the first is for the ID 0, and after the last comes the
    /// first again.
    pub fn numbers(&self) -> &[u8] {
        &self.numbers[..self.count]
    }

    /// Those of `list`; `None` if there are none, too many, or some without a token.
    fn new(list: &toml::Value) -> Option<Self> {
        let list = list.as_array()?;
        let mut colors = Self {
            numbers: [1; PEERS],
            count: list.len(),
        };
        if list.is_empty() || list.len() > PEERS {
            return None;
        }
        for (number, value) in colors.numbers.iter_mut().zip(list) {
            let value = value.as_integer().and_then(|n| u8::try_from(n).ok());
            *number = value.filter(|n| (1..=PEERS).contains(&usize::from(*n)))?;
        }
        Some(colors)
    }
}

impl Default for PeerColors {
    fn default() -> Self {
        Self {
            numbers: [1, 2, 3, 4, 5, 6, 7, 8],
            count: PEERS,
        }
    }
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            avatars: true,
            compact: false,
            media_max_width: 340.0,
            media: MediaPlace::default(),
            albums: Albums::default(),
            bubble_tails: true,
            tail_shape: TailShape::default(),
            group_window_secs: 600,
            dates: Dates::default(),
            initials: Initials::default(),
            peer_colors: PeerColors::default(),
            sender_names: SenderNames::default(),
            statuses: Statuses::default(),
            time: Time::default(),
            fit_text: false,
            links: Links::default(),
            link_row: true,
            quotes: Quotes::default(),
            spoilers: Spoilers::default(),
            reactions: Reactions::default(),
            pinned: PinnedStrip::default(),
            amounts: Amounts::default(),
            files: Files::default(),
            loading: Loading::default(),
            previews: Previews::default(),
            picture_time: PictureTime::default(),
            bare: Bare::default(),
            bot_buttons: BotButtons::default(),
            corner_buttons: CornerButtons::default(),
            beside: Beside::default(),
            selection: Selection::default(),
            selection_bar: SelectionBar::default(),
        }
    }
}

impl Chat {
    /// Lays `[chat]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[chat] {name}");
            match name.as_str() {
                "avatars" => self.avatars = reader.flag(&entry, value).unwrap_or(self.avatars),
                "compact" => self.compact = reader.flag(&entry, value).unwrap_or(self.compact),
                "media_max_width" => {
                    let width = reader.number(&entry, value, 120.0, MAX_SIZE);
                    self.media_max_width = width.unwrap_or(self.media_max_width);
                }
                "media" => {
                    self.media = reader.choice(&entry, value, &MEDIA).unwrap_or(self.media);
                }
                "albums" => {
                    self.albums = reader.choice(&entry, value, &ALBUMS).unwrap_or(self.albums);
                }
                "bubble_tails" => {
                    self.bubble_tails = reader.flag(&entry, value).unwrap_or(self.bubble_tails);
                }
                "tail_shape" => {
                    let shape = reader.choice(&entry, value, &TAIL_SHAPES);
                    self.tail_shape = shape.unwrap_or(self.tail_shape);
                }
                "group_window_secs" => match value.as_integer().and_then(|n| i32::try_from(n).ok())
                {
                    Some(secs) if (0..=3600).contains(&secs) => self.group_window_secs = secs,
                    _ => reader.skip(&entry, "must be a whole number from 0 to 3600"),
                },
                "dates" => {
                    self.dates = reader.choice(&entry, value, &DATES).unwrap_or(self.dates);
                }
                "initials" => {
                    let initials = reader.choice(&entry, value, &INITIALS);
                    self.initials = initials.unwrap_or(self.initials);
                }
                "peer_colors" => match PeerColors::new(value) {
                    Some(colors) => self.peer_colors = colors,
                    None => {
                        reader.skip(&entry, "must be a list of one to eight numbers from 1 to 8")
                    }
                },
                "sender_names" => {
                    let names = reader.choice(&entry, value, &SENDER_NAMES);
                    self.sender_names = names.unwrap_or(self.sender_names);
                }
                "statuses" => {
                    let statuses = reader.choice(&entry, value, &STATUSES);
                    self.statuses = statuses.unwrap_or(self.statuses);
                }
                "time" => self.time = reader.choice(&entry, value, &TIMES).unwrap_or(self.time),
                "links" => {
                    self.links = reader.choice(&entry, value, &LINKS).unwrap_or(self.links);
                }
                "link_row" => {
                    self.link_row = reader.flag(&entry, value).unwrap_or(self.link_row);
                }
                "quotes" => {
                    self.quotes = reader.choice(&entry, value, &QUOTES).unwrap_or(self.quotes);
                }
                "spoilers" => {
                    let spoilers = reader.choice(&entry, value, &SPOILERS);
                    self.spoilers = spoilers.unwrap_or(self.spoilers);
                }
                "reactions" => {
                    let reactions = reader.choice(&entry, value, &REACTIONS);
                    self.reactions = reactions.unwrap_or(self.reactions);
                }
                "pinned" => {
                    self.pinned = reader.choice(&entry, value, &PINNED).unwrap_or(self.pinned);
                }
                "amounts" => {
                    let amounts = reader.choice(&entry, value, &AMOUNTS);
                    self.amounts = amounts.unwrap_or(self.amounts);
                }
                "files" => {
                    self.files = reader.choice(&entry, value, &FILES).unwrap_or(self.files);
                }
                "picture_time" => {
                    let when = reader.choice(&entry, value, &PICTURE_TIMES);
                    self.picture_time = when.unwrap_or(self.picture_time);
                }
                "loading" => {
                    let loading = reader.choice(&entry, value, &LOADING);
                    self.loading = loading.unwrap_or(self.loading);
                }
                "previews" => {
                    let previews = reader.choice(&entry, value, &PREVIEWS);
                    self.previews = previews.unwrap_or(self.previews);
                }
                "bare" => {
                    self.bare = reader.choice(&entry, value, &BARE).unwrap_or(self.bare);
                }
                "bot_buttons" => {
                    let buttons = reader.choice(&entry, value, &BOT_BUTTONS);
                    self.bot_buttons = buttons.unwrap_or(self.bot_buttons);
                }
                "corner_buttons" => {
                    let buttons = reader.choice(&entry, value, &CORNER_BUTTONS);
                    self.corner_buttons = buttons.unwrap_or(self.corner_buttons);
                }
                "beside" => {
                    if let Some(names) = reader.texts(&entry, value) {
                        match Beside::new(&names) {
                            Some(beside) => self.beside = beside,
                            None => reader.skip(&entry, "must be a list of share, reply, react"),
                        }
                    }
                }
                "selection" => {
                    let selection = reader.choice(&entry, value, &SELECTIONS);
                    self.selection = selection.unwrap_or(self.selection);
                }
                "selection_bar" => {
                    let bar = reader.choice(&entry, value, &SELECTION_BARS);
                    self.selection_bar = bar.unwrap_or(self.selection_bar);
                }
                "fit_text" => {
                    self.fit_text = reader.flag(&entry, value).unwrap_or(self.fit_text);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
