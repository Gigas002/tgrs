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

/// How much of `total` bytes is there: `0.5 MiB / 1.5 MiB` or `0.5 / 1.5 MB`; the first alone
/// if it isn't known how many there are.
pub fn loaded(bytes: i64, total: i64, amounts: Amounts) -> String {
    let both = |unit: &str, write: fn(i64) -> String| {
        let [bytes, total] = [bytes, total].map(write);
        format!("{bytes} / {total} {unit}")
    };
    let tenths = |bytes: i64| {
        let tenths = i128::from(bytes) * 10 / i128::from(MEGA);
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    match (amounts, total) {
        (_, ..=0) => size(bytes, amounts),
        (Amounts::Long, MEGA..) => both("MB", tenths),
        (Amounts::Long, KILO..) => both("KB", |bytes| (bytes / KILO).to_string()),
        (Amounts::Long, _) => both("B", |bytes| bytes.to_string()),
        (Amounts::Short, _) => format!("{} / {}", format_size(bytes), format_size(total)),
    }
}

#[cfg(test)]
mod tests;
