//! The texts a user reads, from the Fluent files of `assets/locales`, built in.
//!
//! [`t!`] gives a message by its key: `t!("cancel")` is a `&'static str`, and
//! `t!("chat-unread", count = 3)` fills in arguments and gives a `String`. The tests check
//! that every key used in the workspace exists with the arguments it is given, and that
//! every message is used.
//!
//! There is one language, English. To add another, put its files in
//! `assets/locales/<language>` and choose between the bundles here.

use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};

/// The files of `assets/locales/en`, by name.
const ENGLISH: &[(&str, &str)] = &[
    (
        "cli",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/cli.ftl")),
    ),
    (
        "gui",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/gui.ftl")),
    ),
    (
        "model",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/model.ftl")),
    ),
    (
        "session",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/session.ftl")),
    ),
    (
        "status",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/status.ftl")),
    ),
    (
        "tui",
        include_str!(concat!(env!("TGRS_LOCALES"), "/en/tui.ftl")),
    ),
];

/// The messages, and those without arguments already written out: views ask for them on
/// every frame.
struct Texts {
    bundle: FluentBundle<FluentResource>,
    plain: HashMap<String, String>,
}

static TEXTS: LazyLock<Texts> = LazyLock::new(|| Texts::new(ENGLISH));

impl Texts {
    fn new(files: &[(&str, &str)]) -> Self {
        let mut bundle = FluentBundle::new_concurrent(vec![
            "en".parse().expect("`en` is a language identifier"),
        ]);
        // The marks around an argument are for mixed writing directions; a terminal shows
        // them as boxes
        bundle.set_use_isolating(false);
        let mut keys = Vec::new();
        for (name, text) in files {
            let resource = FluentResource::try_new((*text).to_owned())
                .unwrap_or_else(|(_, errors)| panic!("{name}.ftl: {errors:?}"));
            keys.extend(keys_of(text).map(str::to_owned));
            if let Err(errors) = bundle.add_resource(resource) {
                panic!("{name}.ftl: {errors:?}");
            }
        }
        let mut texts = Self {
            bundle,
            plain: HashMap::new(),
        };
        for key in keys {
            // One with arguments can't be written out without them
            if let Some(text) = texts.format(&key, None) {
                texts.plain.insert(key, text);
            }
        }
        texts
    }

    /// The message `key` with `args`, or `None` when it doesn't exist or lacks one.
    fn format(&self, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
        let pattern = self.bundle.get_message(key)?.value()?;
        let mut errors = Vec::new();
        let text = self.bundle.format_pattern(pattern, args, &mut errors);
        errors.is_empty().then(|| text.into_owned())
    }
}

/// The keys of the messages in the Fluent file `text`.
fn keys_of(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| {
        let key = line.split_once('=')?.0.trim_end();
        key.starts_with(|c: char| c.is_ascii_alphabetic())
            .then_some(key)
    })
}

/// The message `key`, which has no arguments; the key itself if there is none.
/// Use [`t!`].
pub fn text(key: &'static str) -> &'static str {
    TEXTS.plain.get(key).map_or(key, String::as_str)
}

/// The message `key` with its arguments; the key itself if there is none.
/// Use [`t!`].
pub fn text_with<const N: usize>(key: &str, args: [(&'static str, FluentValue<'_>); N]) -> String {
    let args = FluentArgs::from_iter(args);
    TEXTS
        .format(key, Some(&args))
        .unwrap_or_else(|| key.to_owned())
}

/// What [`t!`] takes as an argument: text, or a whole number, which can choose
/// a plural form.
pub trait Arg {
    /// It as Fluent takes it.
    fn value(&self) -> FluentValue<'_>;
}

impl Arg for str {
    fn value(&self) -> FluentValue<'_> {
        FluentValue::String(Cow::Borrowed(self))
    }
}

impl Arg for String {
    fn value(&self) -> FluentValue<'_> {
        self.as_str().value()
    }
}

impl Arg for Cow<'_, str> {
    fn value(&self) -> FluentValue<'_> {
        self.as_ref().value()
    }
}

impl<T: Arg + ?Sized> Arg for &T {
    fn value(&self) -> FluentValue<'_> {
        (**self).value()
    }
}

macro_rules! number_args {
    ($($number:ty)*) => {
        $(impl Arg for $number {
            fn value(&self) -> FluentValue<'_> {
                FluentValue::from(*self)
            }
        })*
    };
}

number_args! { i32 i64 u32 u64 usize }

/// A text from `assets/locales`: `t!("cancel")`, or with arguments
/// `t!("chat-unread", count = 3)`.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::text($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::text_with(
            $key,
            [$((stringify!($name), $crate::Arg::value(&$value))),+],
        )
    };
}

#[cfg(test)]
mod tests;
