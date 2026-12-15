use std::collections::BTreeMap;

use super::profiles::{trim_outer_punctuation, word_tokens};

pub(super) fn quantity_unit_profile(text: &str) -> BTreeMap<(String, String), usize> {
    let tokens: Vec<&str> = text
        .split_whitespace()
        .map(trim_outer_punctuation)
        .filter(|tok| !tok.is_empty())
        .collect();
    let mut counts = BTreeMap::new();
    for pair in tokens.windows(2) {
        let number = pair[0];
        let unit = pair[1].to_ascii_lowercase();
        if number.chars().any(|ch| ch.is_ascii_digit()) && is_known_unit(&unit) {
            *counts.entry((number.to_owned(), unit)).or_insert(0) += 1;
        }
    }
    counts
}

fn is_known_unit(word: &str) -> bool {
    matches!(
        word,
        "day"
            | "days"
            | "hour"
            | "hours"
            | "hr"
            | "hrs"
            | "minute"
            | "minutes"
            | "min"
            | "mins"
            | "second"
            | "seconds"
            | "sec"
            | "secs"
            | "ms"
            | "millisecond"
            | "milliseconds"
            | "us"
            | "microsecond"
            | "microseconds"
            | "ns"
            | "nanosecond"
            | "nanoseconds"
            | "week"
            | "weeks"
            | "month"
            | "months"
            | "year"
            | "years"
            | "byte"
            | "bytes"
            | "kb"
            | "kib"
            | "mb"
            | "mib"
            | "gb"
            | "gib"
            | "tb"
            | "tib"
            | "kg"
            | "mg"
            | "lb"
            | "lbs"
            | "oz"
            | "km"
            | "cm"
            | "mm"
            | "ft"
            | "mi"
            | "utc"
            | "gmt"
            | "pst"
            | "pdt"
            | "est"
            | "edt"
            | "cst"
            | "cdt"
            | "mst"
            | "mdt"
            | "cet"
            | "cest"
            | "jst"
            | "ist"
            | "usd"
            | "eur"
            | "gbp"
            | "cad"
            | "aud"
            | "jpy"
            | "chf"
            | "percent"
            | "pct"
            | "bps"
    )
}

pub(super) fn comparator_profile(text: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        let rest = &text[index..];
        if rest.starts_with("<=") {
            *counts.entry("<=").or_insert(0) += 1;
            let _ = chars.next();
            continue;
        }
        if rest.starts_with(">=") {
            *counts.entry(">=").or_insert(0) += 1;
            let _ = chars.next();
            continue;
        }
        if rest.starts_with("!=") {
            *counts.entry("!=").or_insert(0) += 1;
            let _ = chars.next();
            continue;
        }
        if rest.starts_with("==") {
            *counts.entry("==").or_insert(0) += 1;
            let _ = chars.next();
            continue;
        }
        match ch {
            '\u{2264}' => *counts.entry("<=").or_insert(0) += 1,
            '\u{2265}' => *counts.entry(">=").or_insert(0) += 1,
            '<' => *counts.entry("<").or_insert(0) += 1,
            '>' => *counts.entry(">").or_insert(0) += 1,
            _ => {}
        }
    }

    let words = word_tokens(text);
    for (idx, word) in words.iter().enumerate() {
        let next = words.get(idx + 1).map(String::as_str);
        let next2 = words.get(idx + 2).map(String::as_str);
        match (word.as_str(), next, next2) {
            ("at", Some("most"), _) => *counts.entry("at_most").or_insert(0) += 1,
            ("at", Some("least"), _) => *counts.entry("at_least").or_insert(0) += 1,
            ("no", Some("more"), Some("than")) => *counts.entry("no_more_than").or_insert(0) += 1,
            ("no", Some("less"), Some("than")) => *counts.entry("no_less_than").or_insert(0) += 1,
            ("less", Some("than"), _) => *counts.entry("less_than").or_insert(0) += 1,
            ("more", Some("than"), _) => *counts.entry("more_than").or_insert(0) += 1,
            ("fewer", Some("than"), _) => *counts.entry("fewer_than").or_insert(0) += 1,
            ("greater", Some("than"), _) => *counts.entry("greater_than").or_insert(0) += 1,
            ("under", _, _) => *counts.entry("under").or_insert(0) += 1,
            ("over", _, _) => *counts.entry("over").or_insert(0) += 1,
            ("below", _, _) => *counts.entry("below").or_insert(0) += 1,
            ("above", _, _) => *counts.entry("above").or_insert(0) += 1,
            ("minimum", _, _) => *counts.entry("minimum").or_insert(0) += 1,
            ("maximum", _, _) => *counts.entry("maximum").or_insert(0) += 1,
            ("exceed" | "exceeds" | "exceeding", _, _) => *counts.entry("exceed").or_insert(0) += 1,
            ("capped", _, _) => *counts.entry("capped").or_insert(0) += 1,
            _ => {}
        }
    }
    counts
}

pub(super) fn quoted_span_profile(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut in_straight = false;
    let mut current = String::new();
    for ch in text.chars() {
        if ch == '"' {
            if in_straight {
                if !current.is_empty() {
                    *counts.entry(core::mem::take(&mut current)).or_insert(0) += 1;
                }
                in_straight = false;
            } else {
                in_straight = true;
                current.clear();
            }
        } else if in_straight {
            current.push(ch);
        }
    }

    let mut in_curly = false;
    let mut curly = String::new();
    for ch in text.chars() {
        if ch == '\u{201C}' {
            in_curly = true;
            curly.clear();
        } else if ch == '\u{201D}' && in_curly {
            if !curly.is_empty() {
                *counts.entry(core::mem::take(&mut curly)).or_insert(0) += 1;
            }
            in_curly = false;
        } else if in_curly {
            curly.push(ch);
        }
    }
    counts
}
