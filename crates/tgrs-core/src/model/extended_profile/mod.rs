//! Extended profile & account tools: connected websites, birthday, personal channel,
//! profile accent colors, and phone privacy masking (`#53`).

/// One website logged in via Telegram Login Widget (`account.getWebAuthorizations`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebAuthorization {
    /// Unique authorization hash / website id.
    pub hash: i64,
    /// Website domain (e.g. `fragment.com`).
    pub domain: String,
    /// Browser string.
    pub browser: String,
    /// Platform / OS string.
    pub platform: String,
    /// Approximate region / location.
    pub region: String,
    /// Last active Unix timestamp (seconds).
    pub date_active: i32,
}

/// Curated Telegram profile accent color palette presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileColorOption {
    /// Telegram accent color id (`0..=6` classic Telegram colors).
    pub id: i32,
    /// Human-readable label.
    pub label: &'static str,
}

impl ProfileColorOption {
    /// Standard Telegram profile accent color presets.
    pub const ALL: [Self; 7] = [
        Self {
            id: 0,
            label: "Red",
        },
        Self {
            id: 1,
            label: "Orange",
        },
        Self {
            id: 2,
            label: "Violet",
        },
        Self {
            id: 3,
            label: "Green",
        },
        Self {
            id: 4,
            label: "Cyan",
        },
        Self {
            id: 5,
            label: "Blue",
        },
        Self {
            id: 6,
            label: "Pink",
        },
    ];
}

/// A Telegram user's birthday (`DD.MM` or `DD.MM.YYYY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Birthdate {
    /// Day of month (`1..=31`).
    pub day: i32,
    /// Month of year (`1..=12`).
    pub month: i32,
    /// Optional birth year (`1900..=2100`).
    pub year: Option<i32>,
}

impl Birthdate {
    /// Formats as `DD.MM` or `DD.MM.YYYY`.
    pub fn format(self) -> String {
        match self.year {
            Some(y) => format!("{:02}.{:02}.{y:04}", self.day, self.month),
            None => format!("{:02}.{:02}", self.day, self.month),
        }
    }
}

/// Parses `"DD.MM"` or `"DD.MM.YYYY"` into a validated [`Birthdate`].
pub fn parse_birthdate(input: &str) -> Option<Birthdate> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if parts
        .iter()
        .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let day: i32 = parts[0].parse().ok()?;
    let month: i32 = parts[1].parse().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let year = if parts.len() == 3 {
        let y: i32 = parts[2].parse().ok()?;
        if !(1900..=2100).contains(&y) {
            return None;
        }
        Some(y)
    } else {
        None
    };
    let is_leap = year.is_none_or(|y| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0);
    let max_day = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=max_day).contains(&day) {
        return None;
    }
    Some(Birthdate { day, month, year })
}

#[cfg(test)]
mod tests;
