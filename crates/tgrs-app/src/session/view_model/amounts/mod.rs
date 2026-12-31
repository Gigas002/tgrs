//! How long something takes and how large it is, as the theme's `[chat] amounts` writes it.

use tgrs_core::model::{format_duration, format_size};

use crate::theme::chat::Amounts;

const KILO: i64 = 1024;
const MEGA: i64 = KILO * KILO;

/// `secs` seconds: `1:05` or `01:05`, and `1:01:05` from one hour on.
pub fn length(secs: i32, amounts: Amounts) -> String {
    let short = format_duration(secs);
    let minutes = secs / 60;
    match amounts {
        Amounts::Long if minutes < 10 => format!("0{short}"),
        Amounts::Short | Amounts::Long => short,
    }
}

/// `bytes`: `1.5 MiB` or `1.5 MB`, which are the same.
pub fn size(bytes: i64, amounts: Amounts) -> String {
    let tenths = |unit: i64| {
        let tenths = i128::from(bytes) * 10 / i128::from(unit);
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    match (amounts, bytes) {
        (Amounts::Long, MEGA..) => format!("{} MB", tenths(MEGA)),
        (Amounts::Long, KILO..) => format!("{} KB", tenths(KILO)),
        (Amounts::Short | Amounts::Long, _) => format_size(bytes),
    }
}

#[cfg(test)]
mod tests;
