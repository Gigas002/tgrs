//! Messages that are nothing but a few emoji (`[chat] bare = "floating"`).

#[cfg(test)]
mod tests;

/// The most emoji that are drawn large: `kIsolatedEmojiLimit` of Telegram Desktop.
const MOST: usize = 3;

/// Asks for an emoji where a sign can be a letter as well.
const AS_EMOJI: char = '\u{fe0f}';
/// Makes one emoji of those beside it.
const JOINER: char = '\u{200d}';
/// The square around a digit.
const KEYCAP: char = '\u{20e3}';

/// Signs that are emoji by themselves.
const EMOJI: &[(char, char)] = &[
    ('\u{231a}', '\u{231b}'),
    ('\u{23e9}', '\u{23ec}'),
    ('\u{23f0}', '\u{23f0}'),
    ('\u{23f3}', '\u{23f3}'),
    ('\u{25fd}', '\u{25fe}'),
    ('\u{2600}', '\u{2604}'),
    ('\u{260e}', '\u{260e}'),
    ('\u{2611}', '\u{2611}'),
    ('\u{2614}', '\u{2615}'),
    ('\u{2618}', '\u{2618}'),
    ('\u{261d}', '\u{261d}'),
    ('\u{2620}', '\u{2620}'),
    ('\u{2622}', '\u{2623}'),
    ('\u{2626}', '\u{2626}'),
    ('\u{262a}', '\u{262a}'),
    ('\u{262e}', '\u{262f}'),
    ('\u{2638}', '\u{263a}'),
    ('\u{2640}', '\u{2640}'),
    ('\u{2642}', '\u{2642}'),
    ('\u{2648}', '\u{2653}'),
    ('\u{265f}', '\u{2660}'),
    ('\u{2663}', '\u{2663}'),
    ('\u{2665}', '\u{2666}'),
    ('\u{2668}', '\u{2668}'),
    ('\u{267b}', '\u{267b}'),
    ('\u{267e}', '\u{267f}'),
    ('\u{2692}', '\u{2697}'),
    ('\u{2699}', '\u{2699}'),
    ('\u{269b}', '\u{269c}'),
    ('\u{26a0}', '\u{26a1}'),
    ('\u{26a7}', '\u{26a7}'),
    ('\u{26aa}', '\u{26ab}'),
    ('\u{26b0}', '\u{26b1}'),
    ('\u{26bd}', '\u{26be}'),
    ('\u{26c4}', '\u{26c5}'),
    ('\u{26c8}', '\u{26c8}'),
    ('\u{26ce}', '\u{26cf}'),
    ('\u{26d1}', '\u{26d1}'),
    ('\u{26d3}', '\u{26d4}'),
    ('\u{26e9}', '\u{26ea}'),
    ('\u{26f0}', '\u{26f5}'),
    ('\u{26f7}', '\u{26fa}'),
    ('\u{26fd}', '\u{26fd}'),
    ('\u{2702}', '\u{2702}'),
    ('\u{2705}', '\u{2705}'),
    ('\u{2708}', '\u{270d}'),
    ('\u{270f}', '\u{270f}'),
    ('\u{2712}', '\u{2712}'),
    ('\u{2714}', '\u{2714}'),
    ('\u{2716}', '\u{2716}'),
    ('\u{271d}', '\u{271d}'),
    ('\u{2721}', '\u{2721}'),
    ('\u{2728}', '\u{2728}'),
    ('\u{2733}', '\u{2734}'),
    ('\u{2744}', '\u{2744}'),
    ('\u{2747}', '\u{2747}'),
    ('\u{274c}', '\u{274c}'),
    ('\u{274e}', '\u{274e}'),
    ('\u{2753}', '\u{2755}'),
    ('\u{2757}', '\u{2757}'),
    ('\u{2763}', '\u{2764}'),
    ('\u{2795}', '\u{2797}'),
    ('\u{27a1}', '\u{27a1}'),
    ('\u{27b0}', '\u{27b0}'),
    ('\u{27bf}', '\u{27bf}'),
    ('\u{2b1b}', '\u{2b1c}'),
    ('\u{2b50}', '\u{2b50}'),
    ('\u{2b55}', '\u{2b55}'),
    ('\u{1f004}', '\u{1f004}'),
    ('\u{1f0cf}', '\u{1f0cf}'),
    ('\u{1f170}', '\u{1f171}'),
    ('\u{1f17e}', '\u{1f17f}'),
    ('\u{1f18e}', '\u{1f18e}'),
    ('\u{1f191}', '\u{1f19a}'),
    ('\u{1f201}', '\u{1f202}'),
    ('\u{1f21a}', '\u{1f21a}'),
    ('\u{1f22f}', '\u{1f22f}'),
    ('\u{1f232}', '\u{1f23a}'),
    ('\u{1f250}', '\u{1f251}'),
    ('\u{1f300}', '\u{1f3fa}'),
    ('\u{1f400}', '\u{1f64f}'),
    ('\u{1f680}', '\u{1f6ff}'),
    ('\u{1f7e0}', '\u{1f7eb}'),
    ('\u{1f7f0}', '\u{1f7f0}'),
    ('\u{1f90c}', '\u{1f9ff}'),
    ('\u{1fa70}', '\u{1faff}'),
];

/// The emoji of `text`, if it is one to three of them and nothing else.
pub(super) fn alone(text: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (first, after) = rest.split_at(first_emoji(rest)?);
        if found.len() == MOST {
            return None;
        }
        found.push(first.to_owned());
        rest = after;
    }
    Some(found).filter(|found| !found.is_empty())
}

/// How many bytes of `text` its first emoji has, if it begins with one.
fn first_emoji(text: &str) -> Option<usize> {
    let mut signs = text.chars().peekable();
    let first = signs.next()?;
    let mut length = first.len_utf8();
    if matches!(first, '0'..='9' | '#' | '*') {
        let asks = signs.next_if_eq(&AS_EMOJI).map_or(0, char::len_utf8);
        let keycap = signs.next_if_eq(&KEYCAP)?;
        return Some(length + asks + keycap.len_utf8());
    }
    if is_of_flag(first) {
        let second = signs.next_if(|sign| is_of_flag(*sign))?;
        return Some(length + second.len_utf8());
    }
    let is_one = |sign, next: Option<&char>| {
        // Those that are letters first have to be asked for
        let asked = next == Some(&AS_EMOJI) && matches!(sign, '\u{a9}'..='\u{3299}');
        asked || EMOJI.iter().any(|(from, to)| (*from..=*to).contains(&sign))
    };
    if !is_one(first, signs.peek()) {
        return None;
    }
    while let Some(sign) = signs.next_if(|sign| is_more(*sign)) {
        length += sign.len_utf8();
        if sign == JOINER {
            let joined = signs.next()?;
            if !is_one(joined, signs.peek()) {
                return None;
            }
            length += joined.len_utf8();
        }
    }
    Some(length)
}

/// Half of a flag.
const fn is_of_flag(sign: char) -> bool {
    matches!(sign, '\u{1f1e6}'..='\u{1f1ff}')
}

/// It changes the emoji before it: its look, its skin or its region, or joins it with the next.
const fn is_more(sign: char) -> bool {
    matches!(sign, AS_EMOJI | JOINER | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
}
