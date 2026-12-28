//! The countries, their calling codes and how their phone numbers are written, as Telegram
//! Desktop has them (`Countries::CountriesInstance`).

mod list;

/// A country, or a part of one with a calling code of its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Country {
    /// Its two capital letters (ISO 3166-1).
    pub iso2: &'static str,
    /// Its name in English.
    pub name: &'static str,
    /// The calling code, without the plus.
    pub code: &'static str,
    /// What its numbers start with after the code, where others have the same code.
    prefix: &'static str,
    /// Where the spaces are in a number after the code, with an `X` for each digit.
    pattern: &'static str,
}

/// All of them, in the order of their two letters.
pub fn all() -> &'static [Country] {
    &list::COUNTRIES
}

/// The country with these two letters.
pub fn by_iso2(iso2: &str) -> Option<&'static Country> {
    all().iter().find(|country| country.iso2 == iso2)
}

/// The country with this calling code; the last of several, as in Telegram Desktop.
pub fn by_code(code: &str) -> Option<&'static Country> {
    all().iter().rfind(|country| country.code == code)
}

/// The calling code that `digits` start with, the longest there is; empty without one.
pub fn calling_code(digits: &str) -> &str {
    let codes = all().iter().map(|country| country.code);
    let longest = codes
        .filter(|code| digits.starts_with(code))
        .map(str::len)
        .max();
    &digits[..longest.unwrap_or(0)]
}

/// How many digits stand together in the number `digits` (with the calling code), the code
/// first; empty if no country has such a number, and only the code if its numbers are written in
/// many ways (`Countries::Groups`).
pub fn groups(digits: &str) -> Vec<usize> {
    let mut best: Option<(&Country, usize)> = None;
    for country in all() {
        let Some(rest) = digits.strip_prefix(country.code) else {
            continue;
        };
        let length = country.code.len() + country.prefix.len();
        if rest.starts_with(country.prefix) && best.is_none_or(|(_, longest)| length > longest) {
            best = Some((country, length));
        }
    }
    let Some((country, _)) = best else {
        return Vec::new();
    };
    let parts = country.pattern.split_whitespace().map(str::len);
    std::iter::once(country.code.len()).chain(parts).collect()
}

/// The number `digits` (with the calling code) with its plus and spaces (`Ui::FormatPhone`).
pub fn format_phone(digits: &str) -> String {
    let groups = groups(digits);
    // The digits before which there is a space; those after the last group stay with it
    let ends = groups.iter().scan(0, |end, length| {
        *end += length;
        Some(*end)
    });
    let last = groups.len().saturating_sub(1).max(1);
    let spaces: Vec<usize> = ends.take(last).collect();
    let mut written = String::from("+");
    for (i, digit) in digits.chars().enumerate() {
        if spaces.contains(&i) {
            written.push(' ');
        }
        written.push(digit);
    }
    written
}

/// The countries that `query` finds: each of its words starts a word of the name. `first` comes
/// before the others (`CountrySelectBox`).
pub fn search(query: &str, first: Option<&'static Country>) -> Vec<&'static Country> {
    let query = query.to_lowercase();
    let wanted: Vec<&str> = query.split_whitespace().collect();
    let matches = |country: &&Country| {
        let mut name = country.name.to_lowercase();
        if country.iso2 == "US" {
            name.push_str(" united states of america");
        }
        let words: Vec<&str> = name.split([' ', '-']).collect();
        let starts = |wanted: &&str| words.iter().any(|word| word.starts_with(*wanted));
        wanted.iter().all(starts)
    };
    let others = all().iter().filter(|country| Some(*country) != first);
    first.into_iter().chain(others).filter(matches).collect()
}

#[cfg(test)]
mod tests;
