use itertools::Itertools;
use unicode_normalization::UnicodeNormalization;

// ALWAYS INCREMENT THIS WHEN CHANGING ANYTHING ABOUT THE TWO FUNCTIONS BELOW!
pub const NORMALIZATION_VERSION: u32 = 2;

/// Shared function to normalize titles and names for the purpose of duplication detection
pub fn normalize_for_unique(input: &str) -> String {
    input
        .nfkc()
        .flat_map(char::to_lowercase)
        .nfkc()
        .map(|c| match c {
            '’' | 'ʼ' | '‘' | '`' | '´' => '\'',
            '‐' | '‑' | '‒' | '–' | '—' | '−' => '-',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .join(" ")
}

/// Shared function to normalize titles and names for the purpose of search
pub fn normalize_for_search(input: &str) -> String {
    input
        .nfd()
        .flat_map(char::to_lowercase)
        .nfd()
        .filter_map(|c| {
            match c {
                c if c.is_alphanumeric() || c.is_whitespace() => Some(c),
                // - and _ are separators. if i search for tang, wu-tan clan should be up
                // there
                '-' | '_' => Some(' '),
                // ( ) and stuff doesnt count as word separator for sorting
                // if its together like (G)I-DLE its kinda not a word and searching i-dle should
                // not rank it higher than any other appearance of idle
                // ok this is a bad example due to the rename but you get the point
                // same for /, 'da' does not rank K/DA ahead of badabingbadaboom or whatever
                _ => None,
            }
        })
        .collect::<String>()
        .split_whitespace()
        .join(" ")
}
