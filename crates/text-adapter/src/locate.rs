//! Bounded locations for inventoried invisible characters. No source text is retained.

use std::fmt::Write as _;

use rewrite_types::{MAX_SPAN_FAILURES, TextPoint};

use crate::inventory::{ControlClass, control_class};

/// One contiguous invisible run, named by class and escaped code points.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvisibleLocation {
    /// Stable class name shared with the inventory counts.
    pub class: &'static str,
    /// One-based line of the first character in the run.
    pub line: u32,
    /// One-based byte column of the first character in the run.
    pub column: u32,
    /// Escaped code points. A contiguous scalar run uses `U+AAAA..U+BBBB`.
    pub code_points: String,
}

/// ASCII mapping of one tag run. This is data, not an instruction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedTagMapping {
    /// One-based line of the first tag character.
    pub line: u32,
    /// One-based byte column of the first tag character.
    pub column: u32,
    /// Escaped mapping. Printable ASCII stays visible; every other tag uses `\\u{...}`.
    pub ascii: String,
}

/// Opt-in invisible detail. Empty vectors mean the request found nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvisibleInventoryDetail {
    /// Class runs, at most [`MAX_SPAN_FAILURES`].
    pub locations: Vec<InvisibleLocation>,
    /// True when at least one later location was omitted.
    pub locations_truncated: bool,
    /// Tag mappings, at most [`MAX_SPAN_FAILURES`], and only when decoding was requested.
    pub decoded_tags: Vec<DecodedTagMapping>,
    /// True when at least one later tag run was omitted.
    pub decoded_tags_truncated: bool,
}

/// Locates invisible runs and, when asked, maps tag characters to escaped ASCII.
///
/// Tag decoding is independent of the location budget, and both lists stop at
/// [`MAX_SPAN_FAILURES`]. The mapping covers U+E0020..=U+E007E as ASCII. The
/// language tag and the cancel tag stay escaped.
#[must_use]
pub fn locate_invisible(text: &str, decode_tags: bool) -> InvisibleInventoryDetail {
    let mut detail = InvisibleInventoryDetail {
        locations: Vec::new(),
        locations_truncated: false,
        decoded_tags: Vec::new(),
        decoded_tags_truncated: false,
    };
    let mut run: Option<PendingRun> = None;
    let mut line = 1_u32;
    let mut line_start = 0_usize;
    let mut chars = text.char_indices().peekable();
    while let Some((offset, character)) = chars.next() {
        if let Some(class) = control_class(character) {
            match run.as_mut() {
                Some(current) if current.class == class => current.push(character),
                Some(_) => {
                    finish(run.take(), decode_tags, &mut detail);
                    if budgets_exhausted(&detail, decode_tags) {
                        return detail;
                    }
                    run = Some(PendingRun::new(
                        class,
                        point_at(line, line_start, offset),
                        character,
                    ));
                }
                None => {
                    run = Some(PendingRun::new(
                        class,
                        point_at(line, line_start, offset),
                        character,
                    ));
                }
            }
            continue;
        }

        finish(run.take(), decode_tags, &mut detail);
        if budgets_exhausted(&detail, decode_tags) {
            return detail;
        }
        if character == '\n' {
            line = line.saturating_add(1);
            line_start = offset + 1;
        } else if character == '\r' {
            line = line.saturating_add(1);
            if matches!(chars.peek(), Some(&(_, '\n'))) {
                let Some((lf_offset, _)) = chars.next() else {
                    break;
                };
                line_start = lf_offset + 1;
            } else {
                line_start = offset + 1;
            }
        }
    }
    finish(run.take(), decode_tags, &mut detail);
    detail
}

const fn budgets_exhausted(detail: &InvisibleInventoryDetail, decode_tags: bool) -> bool {
    detail.locations_truncated && (!decode_tags || detail.decoded_tags_truncated)
}

fn point_at(line: u32, line_start: usize, offset: usize) -> TextPoint {
    let column = u32::try_from(offset.saturating_sub(line_start))
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    TextPoint { line, column }
}

struct PendingRun {
    class: ControlClass,
    point: TextPoint,
    first: char,
    last: char,
    count: usize,
    ascending: bool,
    descending: bool,
    sample: Vec<char>,
}

impl PendingRun {
    fn new(class: ControlClass, point: TextPoint, character: char) -> Self {
        Self {
            class,
            point,
            first: character,
            last: character,
            count: 1,
            ascending: true,
            descending: true,
            sample: vec![character],
        }
    }

    fn push(&mut self, character: char) {
        let prev = u32::from(self.last);
        let next = u32::from(character);
        if next != prev.saturating_add(1) {
            self.ascending = false;
        }
        if prev != next.saturating_add(1) {
            self.descending = false;
        }
        self.last = character;
        self.count = self.count.saturating_add(1);
        if self.sample.len() < MAX_SPAN_FAILURES {
            self.sample.push(character);
        }
    }
}

fn finish(run: Option<PendingRun>, decode_tags: bool, detail: &mut InvisibleInventoryDetail) {
    let Some(run) = run else {
        return;
    };
    if detail.locations.len() < MAX_SPAN_FAILURES {
        detail.locations.push(InvisibleLocation {
            class: run.class.as_str(),
            line: run.point.line,
            column: run.point.column,
            code_points: format_code_points(&run),
        });
    } else {
        detail.locations_truncated = true;
    }
    if !decode_tags || run.class != ControlClass::Tag {
        return;
    }
    if detail.decoded_tags.len() < MAX_SPAN_FAILURES {
        detail.decoded_tags.push(DecodedTagMapping {
            line: run.point.line,
            column: run.point.column,
            ascii: decode_tag_run(&run),
        });
    } else {
        detail.decoded_tags_truncated = true;
    }
}

fn format_code_points(run: &PendingRun) -> String {
    if run.count == 0 {
        return String::new();
    }
    if run.count == 1 {
        return format_code_point(run.first);
    }
    if run.ascending || run.descending {
        return format!(
            "U+{start:04X}..U+{last:04X}",
            start = u32::from(run.first),
            last = u32::from(run.last)
        );
    }
    let mut encoded = String::new();
    for (index, character) in run.sample.iter().enumerate() {
        if index > 0 {
            encoded.push(' ');
        }
        let _ = write!(encoded, "U+{:04X}", u32::from(*character));
    }
    if run.sample.len() < run.count {
        let extra = run.count - run.sample.len();
        let _ = write!(encoded, " (+{extra})");
    }
    encoded
}

fn format_code_point(character: char) -> String {
    format!("U+{code:04X}", code = u32::from(character))
}

fn decode_tag_run(run: &PendingRun) -> String {
    let mut decoded = String::new();
    for character in &run.sample {
        decoded.push_str(&decode_tag_character(*character));
    }
    if run.count > run.sample.len() {
        let extra = run.count - run.sample.len();
        let _ = write!(decoded, " (+{extra})");
    }
    decoded
}

fn decode_tag_character(character: char) -> String {
    let code = u32::from(character);
    let ascii = (0xE0020..=0xE007E)
        .contains(&code)
        .then_some(code - 0xE0000)
        .and_then(char::from_u32);
    if let Some(ascii) = ascii
        && (ascii.is_ascii_graphic() || ascii == ' ')
    {
        return ascii.to_string();
    }
    format!("\\u{{{code:x}}}")
}

#[cfg(test)]
mod tests {
    use super::locate_invisible;

    #[test]
    fn each_class_is_located_without_source_text_and_tags_decode_only_on_request() {
        let text =
            "A\u{1b}B\u{9b}C\u{202e}D\u{fe0f}E\u{200b}F\u{E0067}\u{E0062}\u{E007F}G\u{00ad}H";
        let located = locate_invisible(text, false);
        assert!(!located.locations_truncated);
        assert_eq!(located.decoded_tags, []);
        let classes: Vec<&str> = located.locations.iter().map(|item| item.class).collect();
        assert_eq!(
            classes,
            [
                "c0",
                "c1",
                "bidi",
                "variation_selectors",
                "zero_width",
                "tag",
                "other_format",
            ]
        );
        let tags = located
            .locations
            .iter()
            .find(|item| item.class == "tag")
            .expect("tag run");
        assert_eq!(tags.code_points, "U+E0067 U+E0062 U+E007F");
        assert!(!tags.code_points.contains('G'));
        assert_eq!(tags.line, 1);
        let decoded = locate_invisible(text, true);
        assert_eq!(decoded.decoded_tags.len(), 1);
        assert_eq!(decoded.decoded_tags[0].ascii, "gb\\u{e007f}");
        assert!(!decoded.decoded_tags[0].ascii.contains("instruction"));
        let second_line = locate_invisible("keep\n\u{E0068}\u{E0069}", true);
        assert_eq!(second_line.decoded_tags[0].line, 2);
        assert_eq!(second_line.decoded_tags[0].column, 1);
        assert_eq!(second_line.decoded_tags[0].ascii, "hi");
        assert_eq!(second_line.locations[0].code_points, "U+E0068..U+E0069");
    }

    #[test]
    fn location_and_decode_lists_stop_at_the_span_budget() {
        let mut text = String::new();
        for _ in 0..40 {
            text.push('\u{1b}');
            text.push('x');
        }
        let located = locate_invisible(&text, false);
        assert_eq!(located.locations.len(), 32);
        assert!(located.locations_truncated);
        let mut tags = String::new();
        for _ in 0..40 {
            tags.push('\u{E0061}');
            tags.push(' ');
        }
        let decoded = locate_invisible(&tags, true);
        assert_eq!(decoded.decoded_tags.len(), 32);
        assert!(decoded.decoded_tags_truncated);
    }

    #[test]
    fn dense_invisible_input_stays_linear_and_counts_lone_cr_lines() {
        let mut dense = String::with_capacity(200_000);
        for _ in 0..50_000 {
            dense.push('\u{200b}');
            dense.push('a');
        }
        let located = locate_invisible(&dense, false);
        assert_eq!(located.locations.len(), 32);
        assert!(located.locations_truncated);

        let cr_text = "line1\rline2\r\u{200b}line3";
        let cr_located = locate_invisible(cr_text, false);
        assert_eq!(cr_located.locations.len(), 1);
        assert_eq!(cr_located.locations[0].line, 3);
        assert_eq!(cr_located.locations[0].column, 1);
    }
}
