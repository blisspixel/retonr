use std::collections::BTreeMap;

pub(super) fn word_tokens(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        let is_word = ch.is_alphanumeric() || ch == '\'' || ch == '\u{2019}';
        if is_word {
            if ch == '\u{2019}' {
                current.push('\'');
            } else {
                current.extend(ch.to_lowercase());
            }
        } else if !current.is_empty() {
            let trimmed = current.trim_matches('\'');
            if !trimmed.is_empty() {
                words.push(trimmed.to_owned());
            }
            current.clear();
        }
    }
    let trimmed = current.trim_matches('\'');
    if !trimmed.is_empty() {
        words.push(trimmed.to_owned());
    }
    words
}

pub(super) fn negation_profile(text: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for word in word_tokens(text) {
        let marker = match word.as_str() {
            "not" | "cannot" | "can't" | "don't" | "doesn't" | "didn't" | "won't" | "wouldn't"
            | "shouldn't" | "mustn't" | "isn't" | "aren't" | "wasn't" | "weren't" | "hasn't"
            | "haven't" | "hadn't" | "couldn't" | "needn't" | "shan't" => Some("neg"),
            "never" => Some("never"),
            "always" => Some("always"),
            "no" | "none" | "neither" | "nor" | "nothing" | "nobody" | "nowhere" => Some("no"),
            "without" => Some("without"),
            "prohibited" | "forbidden" | "disallowed" => Some("prohibited"),
            "permitted" | "allowed" => Some("permitted"),
            "denied" | "refused" | "rejected" | "revoked" | "blocked" => Some("denied"),
            "approved" | "authorized" | "granted" => Some("approved"),
            "disabled" | "unavailable" | "ineligible" | "excluded" | "unable" => Some("disabled"),
            "enabled" | "available" | "eligible" | "included" => Some("enabled"),
            "unverified" | "unapproved" | "unauthorized" | "unsupported" | "unsafe" | "invalid" => {
                Some("negative_attr")
            }
            "nonrefundable" => Some("nonrefundable"),
            "refundable" => Some("refundable"),
            _ => None,
        };
        if let Some(key) = marker {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let nonrefundable_hyphenated = count_hyphenated_non_refundable(text);
    if nonrefundable_hyphenated > 0 {
        *counts.entry("nonrefundable").or_insert(0) += nonrefundable_hyphenated;
        if let Some(refundable) = counts.get_mut("refundable") {
            *refundable = refundable.saturating_sub(nonrefundable_hyphenated);
            if *refundable == 0 {
                counts.remove("refundable");
            }
        }
    }
    counts
}

fn count_hyphenated_non_refundable(text: &str) -> usize {
    const NEEDLE: &[u8] = b"non-refundable";
    let bytes = text.as_bytes();
    if bytes.len() < NEEDLE.len() {
        return 0;
    }
    let mut count = 0_usize;
    let mut index = 0_usize;
    while index + NEEDLE.len() <= bytes.len() {
        if bytes[index..index + NEEDLE.len()].eq_ignore_ascii_case(NEEDLE) {
            let before_ok = index == 0
                || !text[..index]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            let after_idx = index + NEEDLE.len();
            let after_ok = after_idx == text.len()
                || !text[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
            if before_ok && after_ok {
                count += 1;
                index = after_idx;
                continue;
            }
        }
        let step = text[index..].chars().next().map_or(1, char::len_utf8);
        index += step;
    }
    count
}

pub(super) fn modality_profile(text: &str) -> BTreeMap<&'static str, usize> {
    let words = word_tokens(text);
    let mut counts = BTreeMap::new();
    for (index, word) in words.iter().enumerate() {
        let next_is_not = words.get(index + 1).is_some_and(|next| next == "not");
        let bucket = match word.as_str() {
            "mustn't" | "shan't" => Some("prohibition"),
            "must" | "shall" | "may" if next_is_not => Some("prohibition"),
            "must" | "shall" | "required" | "requires" | "require" | "mandatory" | "obligated" => {
                Some("obligation")
            }
            "shouldn't" => Some("discouraged"),
            "should" if next_is_not => Some("discouraged"),
            "should" | "ought" | "recommended" | "recommend" => Some("recommendation"),
            "may" | "might" | "optional" | "optionally" | "permitted" | "allowed" => {
                Some("permission")
            }
            "cannot" | "can't" | "couldn't" => Some("inability"),
            "can" | "could" if next_is_not => Some("inability"),
            "can" | "could" => Some("ability"),
            "won't" => Some("negative_commitment"),
            "will" if next_is_not => Some("negative_commitment"),
            "will" => Some("commitment"),
            "guarantee" | "guarantees" | "guaranteed" => Some("guarantee"),
            _ => None,
        };
        if let Some(key) = bucket {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    counts
}

pub(super) fn identifier_profile(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for span in backtick_spans(text) {
        *counts.entry(format!("code:{span}")).or_insert(0) += 1;
    }
    for raw in text.split_whitespace() {
        let cleaned = trim_outer_punctuation(raw);
        if cleaned.is_empty() {
            continue;
        }
        if is_technical_identifier(cleaned) {
            *counts.entry(format!("tech:{cleaned}")).or_insert(0) += 1;
            continue;
        }
        if is_named_proper_token(cleaned) {
            *counts.entry(format!("name:{cleaned}")).or_insert(0) += 1;
        }
    }
    counts
}

fn backtick_spans(text: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut iter = text.split('`');
    let _prefix = iter.next();
    while let Some(code) = iter.next() {
        if iter.next().is_some() && !code.is_empty() {
            spans.push(code.to_owned());
        }
    }
    spans
}

pub(super) fn trim_outer_punctuation(token: &str) -> &str {
    token.trim_matches(|ch: char| {
        matches!(
            ch,
            '.' | ','
                | ';'
                | ':'
                | '!'
                | '?'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '"'
                | '\''
                | '`'
                | '\u{201C}'
                | '\u{201D}'
                | '\u{2018}'
                | '\u{2019}'
        )
    })
}

fn is_technical_identifier(token: &str) -> bool {
    if token.contains("::") {
        return true;
    }
    if (token.contains('/') || token.contains('\\'))
        && token.chars().any(char::is_alphabetic)
        && !token.starts_with("http://")
        && !token.starts_with("https://")
    {
        return true;
    }
    if token.contains('_') && token.chars().any(char::is_alphabetic) {
        return true;
    }
    if token.contains('-') {
        let segments: Vec<&str> = token.split('-').filter(|seg| !seg.is_empty()).collect();
        if segments.len() >= 2 {
            let has_digit = segments
                .iter()
                .any(|seg| seg.chars().any(|ch| ch.is_ascii_digit()));
            let has_alpha = segments
                .iter()
                .any(|seg| seg.chars().any(char::is_alphabetic));
            let uppercase_segments = segments
                .iter()
                .filter(|seg| seg.chars().next().is_some_and(char::is_uppercase))
                .count();
            if (has_digit && has_alpha) || uppercase_segments >= 2 {
                return true;
            }
        }
    }
    let has_internal_upper =
        token.chars().skip(1).any(char::is_uppercase) && token.chars().any(char::is_lowercase);
    if has_internal_upper {
        return true;
    }
    let upper_count = token.chars().filter(char::is_ascii_uppercase).count();
    upper_count >= 2
        && token
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

fn is_named_proper_token(token: &str) -> bool {
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_uppercase() || token.chars().count() < 2 {
        return false;
    }
    if !token
        .chars()
        .all(|ch| ch.is_alphabetic() || ch == '-' || ch == '\'' || ch == '\u{2019}')
    {
        return false;
    }
    if !token.is_ascii() {
        return true;
    }
    !COMMON_CAPITALIZED_FUNCTION_WORDS.contains(&token)
}

const COMMON_CAPITALIZED_FUNCTION_WORDS: &[&str] = &[
    "Actually",
    "Additionally",
    "After",
    "All",
    "Allow",
    "Although",
    "Always",
    "Any",
    "As",
    "At",
    "Avoid",
    "Basically",
    "Because",
    "Before",
    "Both",
    "By",
    "Certainly",
    "Check",
    "Confirm",
    "Consequently",
    "Contact",
    "Customers",
    "Deny",
    "Did",
    "Do",
    "Does",
    "During",
    "Each",
    "Either",
    "Engineers",
    "Ensure",
    "Escalate",
    "Even",
    "Every",
    "Finally",
    "First",
    "For",
    "From",
    "Furthermore",
    "Going",
    "Grant",
    "Having",
    "He",
    "Hold",
    "However",
    "If",
    "Importantly",
    "In",
    "Indeed",
    "Instead",
    "It",
    "Just",
    "Keep",
    "Let",
    "Maintain",
    "Meanwhile",
    "Moreover",
    "Never",
    "Next",
    "No",
    "None",
    "Neither",
    "Notably",
    "Note",
    "Notify",
    "On",
    "Only",
    "Operators",
    "Otherwise",
    "Our",
    "Overall",
    "Over",
    "Pause",
    "Please",
    "Refuse",
    "Reject",
    "Return",
    "Review",
    "Second",
    "Send",
    "She",
    "Since",
    "Some",
    "Still",
    "Stop",
    "Submit",
    "Support",
    "Teams",
    "That",
    "The",
    "Their",
    "Then",
    "Therefore",
    "These",
    "They",
    "Third",
    "This",
    "Those",
    "To",
    "Ultimately",
    "Under",
    "Unless",
    "Update",
    "Use",
    "Users",
    "Verify",
    "Wait",
    "We",
    "When",
    "While",
    "With",
    "Within",
    "Without",
    "Yet",
    "You",
    "Your",
];
