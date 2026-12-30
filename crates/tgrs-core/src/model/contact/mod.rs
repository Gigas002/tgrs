//! Backend-neutral Telegram contact records and shared contact cards (`#50`).

/// One entry in the user's Telegram Contacts book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContactRecord {
    /// Telegram user identifier.
    pub user_id: i64,
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: String,
    /// Phone number (may be empty if hidden).
    pub phone_number: String,
    /// Primary `@username` without leading `@`, if any.
    pub username: String,
    /// Whether the user is currently online.
    pub is_online: bool,
}

impl ContactRecord {
    /// Full display name (`first_name last_name`, trimmed).
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_owned()
    }

    /// True if `query` matches name, username, or phone number (case-insensitive).
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        self.full_name().to_ascii_lowercase().contains(&q)
            || self.username.to_ascii_lowercase().contains(&q)
            || self.phone_number.to_ascii_lowercase().contains(&q)
    }
}

/// A shared contact card embedded in a Telegram message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageContact {
    /// Contact phone number.
    pub phone_number: String,
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: String,
    /// Linked Telegram user identifier (`0` if not registered on Telegram).
    pub user_id: i64,
}

impl MessageContact {
    /// Display name for the contact card.
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_owned()
    }
}

/// Parses `"First [Last] +1234567890"` into `(first_name, last_name, phone)` for the Add Contact drawer.
pub fn parse_add_contact_input(input: &str) -> Option<(String, String, String)> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let phone_idx = tokens.iter().rposition(|t| {
        t.chars().any(|c| c.is_ascii_digit())
            && t.chars().all(|c| c.is_ascii_digit() || "+-()".contains(c))
    })?;
    let phone = tokens[phone_idx].to_owned();
    let names: Vec<&str> = tokens
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != phone_idx)
        .map(|(_, &t)| t)
        .collect();
    if names.is_empty() {
        return None;
    }
    let first = names[0].to_owned();
    let last = names[1..].join(" ");
    Some((first, last, phone))
}

#[cfg(test)]
mod tests;
