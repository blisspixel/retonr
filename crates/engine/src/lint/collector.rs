use std::collections::BTreeMap;

use rewrite_types::{EditorialFinding, FindingSpan, TextPoint};

use super::FindingLimitExceeded;

pub(super) struct FindingCollector {
    findings: Vec<EditorialFinding>,
    maximum: usize,
    exceeded: bool,
    lines: LineIndex,
    rule_spans: BTreeMap<String, BTreeMap<usize, usize>>,
}

impl FindingCollector {
    pub(super) fn new(text: &str, maximum: usize) -> Self {
        Self {
            findings: Vec::new(),
            maximum,
            exceeded: false,
            lines: LineIndex::new(text),
            rule_spans: BTreeMap::new(),
        }
    }

    /// Locates `start..end` in the same text passed to `new`.
    pub(super) fn locate(&self, text: &str, start: usize, end: usize) -> Option<FindingSpan> {
        if end < start
            || end > text.len()
            || !text.is_char_boundary(start)
            || !text.is_char_boundary(end)
        {
            return None;
        }
        let point = self.lines.point(start)?;
        Some(FindingSpan {
            start: u32::try_from(start).ok()?,
            end: u32::try_from(end).ok()?,
            line: point.line,
            column: point.column,
        })
    }

    pub(super) fn push(&mut self, finding: EditorialFinding) {
        if self.findings.len() >= self.maximum {
            self.exceeded = true;
        } else {
            if let Some(span) = finding.span {
                let start = byte_offset(span.start);
                let end = byte_offset(span.end);
                let intervals = self.rule_spans.entry(finding.rule_id.clone()).or_default();
                insert_disjoint_interval(intervals, start, end);
            }
            self.findings.push(finding);
        }
    }

    pub(super) fn remaining(&self) -> usize {
        self.maximum.saturating_sub(self.findings.len())
    }

    pub(super) const fn exceeded(&self) -> bool {
        self.exceeded
    }

    pub(super) fn refuse(&mut self) {
        self.exceeded = true;
    }

    pub(super) fn finish(self) -> Result<Vec<EditorialFinding>, FindingLimitExceeded> {
        if self.exceeded {
            Err(FindingLimitExceeded)
        } else {
            Ok(self.findings)
        }
    }

    pub(super) fn into_findings(self) -> Vec<EditorialFinding> {
        self.findings
    }

    pub(super) fn overlaps_rule(&self, rule_id: &str, start: usize, end: usize) -> bool {
        if start >= end {
            return false;
        }
        self.rule_spans
            .get(rule_id)
            .and_then(|intervals| intervals.range(..end).next_back())
            .is_some_and(|(_, &span_end)| span_end > start)
    }

    pub(super) fn ranges_for(&self, rule_id: &str) -> Vec<(usize, usize)> {
        self.rule_spans.get(rule_id).map_or_else(Vec::new, |map| {
            map.iter().map(|(&start, &end)| (start, end)).collect()
        })
    }
}

fn insert_disjoint_interval(
    intervals: &mut BTreeMap<usize, usize>,
    mut start: usize,
    mut end: usize,
) {
    if start >= end {
        return;
    }
    if let Some((&prev_start, &prev_end)) = intervals.range(..=start).next_back()
        && prev_end > start
    {
        intervals.remove(&prev_start);
        start = prev_start;
        end = end.max(prev_end);
    }
    while let Some((&next_start, &next_end)) = intervals.range(start..).next()
        && next_start < end
    {
        intervals.remove(&next_start);
        end = end.max(next_end);
    }
    intervals.insert(start, end);
}

fn byte_offset(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Newline starts for one document, so each finding does not rescan its prefix.
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut starts = vec![0];
        let bytes = text.as_bytes();
        let mut offset = 0;
        while offset < bytes.len() {
            match bytes[offset] {
                b'\n' => {
                    offset = offset.saturating_add(1);
                    starts.push(offset);
                }
                b'\r' => {
                    if bytes.get(offset + 1) == Some(&b'\n') {
                        offset = offset.saturating_add(2);
                    } else {
                        offset = offset.saturating_add(1);
                    }
                    starts.push(offset);
                }
                _ => {
                    offset = offset.saturating_add(1);
                }
            }
        }
        Self { starts }
    }

    fn point(&self, byte_index: usize) -> Option<TextPoint> {
        let position = self.starts.partition_point(|&start| start <= byte_index);
        let line_index = position.checked_sub(1)?;
        let line_start = *self.starts.get(line_index)?;
        let column_offset = byte_index.checked_sub(line_start)?;
        let line = u32::try_from(line_index).ok()?.checked_add(1)?;
        let column = u32::try_from(column_offset).ok()?.checked_add(1)?;
        Some(TextPoint { line, column })
    }
}
