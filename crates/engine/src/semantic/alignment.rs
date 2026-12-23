use super::{LexicalToken, lexical_token_spans};

/// Maximum Myers edit distance before alignment reports truncation.
const MAX_EDIT_DISTANCE: usize = 512;
/// Maximum snake token comparisons before alignment reports truncation.
const MAX_WORK_STEPS: usize = 8_000_000;

/// One contiguous word-token change between source and candidate, without text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LiteralTokenChange {
    /// Both sides have a differing token run at this boundary.
    Altered {
        /// Byte offset of the first differing source token.
        source_at: usize,
        /// Byte offset of the first differing candidate token.
        candidate_at: usize,
    },
    /// The source has a token run the candidate deleted.
    Missing {
        /// Byte offset of the first missing source token.
        source_at: usize,
    },
    /// The candidate has a token run the source did not contain.
    Added {
        /// Byte offset of the first added candidate token.
        candidate_at: usize,
    },
    /// An identical non-empty token run moved from one location to another.
    Moved {
        /// Byte offset of the source token run.
        source_at: usize,
        /// Byte offset of the candidate destination run.
        candidate_at: usize,
    },
}

/// Bounded alignment result for literal-token abstentions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LiteralTokenAlignment {
    /// Up to `limit` changes in document order.
    pub(crate) changes: Vec<LiteralTokenChange>,
    /// Total contiguous changes, or `None` when alignment exceeded its work cap.
    pub(crate) total_changes: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EditOp {
    Equal,
    Delete(usize),
    Insert(usize),
}

struct Hunk {
    source_start: usize,
    source_end: usize,
    candidate_start: usize,
    candidate_end: usize,
}

/// Aligns lowercased alphanumeric token runs using a bounded Myers diff.
///
/// Tie-break: when an insertion and a deletion trace produce equal diagonal
/// reach, deletions precede insertions so substitutions group contiguously.
/// Returns `None` when token sequences are identical.
pub(crate) fn literal_token_changes(
    source: &str,
    candidate: &str,
    limit: usize,
) -> Option<LiteralTokenAlignment> {
    let source_tokens = lexical_token_spans(source);
    let candidate_tokens = lexical_token_spans(candidate);
    let prefix = common_prefix_len(&source_tokens, &candidate_tokens);
    if prefix == source_tokens.len() && prefix == candidate_tokens.len() {
        return None;
    }
    let suffix = common_suffix_len(&source_tokens[prefix..], &candidate_tokens[prefix..]);
    let mid_source = &source_tokens[prefix..source_tokens.len() - suffix];
    let mid_candidate = &candidate_tokens[prefix..candidate_tokens.len() - suffix];

    if limit == 0 {
        return Some(LiteralTokenAlignment {
            changes: vec![first_change(mid_source, mid_candidate)],
            total_changes: None,
        });
    }

    if mid_source.is_empty() {
        return Some(LiteralTokenAlignment {
            changes: vec![LiteralTokenChange::Added {
                candidate_at: mid_candidate[0].at,
            }],
            total_changes: Some(1),
        });
    }
    if mid_candidate.is_empty() {
        return Some(LiteralTokenAlignment {
            changes: vec![LiteralTokenChange::Missing {
                source_at: mid_source[0].at,
            }],
            total_changes: Some(1),
        });
    }

    let Some(ops) = bounded_myers(mid_source, mid_candidate) else {
        return Some(LiteralTokenAlignment {
            changes: vec![first_change(mid_source, mid_candidate)],
            total_changes: None,
        });
    };

    let hunks = collect_hunks(&ops);
    let mut changes = collapse_moves(&hunks, mid_source, mid_candidate);
    let total = changes.len();
    changes.truncate(limit);
    Some(LiteralTokenAlignment {
        changes,
        total_changes: Some(total),
    })
}

fn first_change(mid_source: &[LexicalToken], mid_candidate: &[LexicalToken]) -> LiteralTokenChange {
    match (mid_source.first(), mid_candidate.first()) {
        (Some(left), Some(right)) => LiteralTokenChange::Altered {
            source_at: left.at,
            candidate_at: right.at,
        },
        (Some(left), None) => LiteralTokenChange::Missing { source_at: left.at },
        (None, Some(right)) => LiteralTokenChange::Added {
            candidate_at: right.at,
        },
        (None, None) => LiteralTokenChange::Missing { source_at: 0 },
    }
}

fn common_prefix_len(left: &[LexicalToken], right: &[LexicalToken]) -> usize {
    left.iter()
        .zip(right.iter())
        .take_while(|(l, r)| l.text == r.text)
        .count()
}

fn common_suffix_len(left: &[LexicalToken], right: &[LexicalToken]) -> usize {
    left.iter()
        .rev()
        .zip(right.iter().rev())
        .take_while(|(l, r)| l.text == r.text)
        .count()
}

fn bounded_myers(source: &[LexicalToken], candidate: &[LexicalToken]) -> Option<Vec<EditOp>> {
    let source_len = source.len();
    let candidate_len = candidate.len();
    if source_len.abs_diff(candidate_len) > MAX_EDIT_DISTANCE {
        return None;
    }
    let max_d = MAX_EDIT_DISTANCE.min(source_len.saturating_add(candidate_len));
    let offset = max_d;
    let width = max_d.saturating_mul(2).saturating_add(1);
    let mut frontier = vec![0_usize; width];
    let mut trace: Vec<Vec<usize>> = Vec::new();
    let mut work_steps = 0_usize;

    for depth in 0..=max_d {
        let mut step_snapshot = Vec::with_capacity(depth + 1);
        let depth_signed = isize::try_from(depth).ok()?;
        let mut diag = -depth_signed;
        while diag <= depth_signed {
            let k_idx = usize::try_from(diag + isize::try_from(offset).ok()?).ok()?;
            let mut source_pos = if diag == -depth_signed
                || (diag != depth_signed && frontier[k_idx - 1] < frontier[k_idx + 1])
            {
                frontier[k_idx + 1]
            } else {
                frontier[k_idx - 1].saturating_add(1)
            };
            let mut cand_pos = usize::try_from(isize::try_from(source_pos).ok()? - diag).ok()?;
            while source_pos < source_len
                && cand_pos < candidate_len
                && source[source_pos].text == candidate[cand_pos].text
            {
                source_pos += 1;
                cand_pos += 1;
                work_steps += 1;
                if work_steps > MAX_WORK_STEPS {
                    return None;
                }
            }
            frontier[k_idx] = source_pos;
            step_snapshot.push(source_pos);
            if source_pos == source_len && cand_pos == candidate_len {
                trace.push(step_snapshot);
                return backtrack(&trace, source_len, candidate_len);
            }
            diag += 2;
        }
        trace.push(step_snapshot);
    }
    None
}

fn snapshot_value(snapshot: &[usize], depth: usize, diag: isize) -> usize {
    let offset = isize::try_from(depth).expect("bounded edit distance fits isize");
    let pos = usize::try_from(isize::midpoint(diag, offset)).expect("valid trace index");
    snapshot[pos]
}

fn backtrack(
    trace: &[Vec<usize>],
    mut source_pos: usize,
    mut cand_pos: usize,
) -> Option<Vec<EditOp>> {
    let mut ops = Vec::new();
    for depth in (1..trace.len()).rev() {
        let prev = &trace[depth - 1];
        let depth_signed = isize::try_from(depth).ok()?;
        let diag = isize::try_from(source_pos).ok()? - isize::try_from(cand_pos).ok()?;
        let prev_diag = if diag == -depth_signed
            || (diag != depth_signed
                && snapshot_value(prev, depth - 1, diag - 1)
                    < snapshot_value(prev, depth - 1, diag + 1))
        {
            diag + 1
        } else {
            diag - 1
        };
        let prev_source = snapshot_value(prev, depth - 1, prev_diag);
        let prev_cand = usize::try_from(isize::try_from(prev_source).ok()? - prev_diag).ok()?;
        while source_pos > prev_source && cand_pos > prev_cand {
            source_pos -= 1;
            cand_pos -= 1;
            ops.push(EditOp::Equal);
        }
        if prev_diag == diag + 1 {
            ops.push(EditOp::Insert(prev_cand));
        } else {
            ops.push(EditOp::Delete(prev_source));
        }
        source_pos = prev_source;
        cand_pos = prev_cand;
    }
    while source_pos > 0 && cand_pos > 0 {
        source_pos -= 1;
        cand_pos -= 1;
        ops.push(EditOp::Equal);
    }
    ops.reverse();
    Some(ops)
}

fn collect_hunks(ops: &[EditOp]) -> Vec<Hunk> {
    let mut hunks = Vec::new();
    let mut del_start = None;
    let mut del_end = 0_usize;
    let mut ins_start = None;
    let mut ins_end = 0_usize;
    let mut cursor_a = 0_usize;
    let mut cursor_b = 0_usize;

    let flush = |hunks: &mut Vec<Hunk>,
                 del_start: &mut Option<usize>,
                 del_end: usize,
                 ins_start: &mut Option<usize>,
                 ins_end: usize,
                 cursor_a: usize,
                 cursor_b: usize| {
        if del_start.is_some() || ins_start.is_some() {
            let s_start = del_start.unwrap_or(cursor_a);
            let s_end = if del_start.is_some() {
                del_end
            } else {
                cursor_a
            };
            let c_start = ins_start.unwrap_or(cursor_b);
            let c_end = if ins_start.is_some() {
                ins_end
            } else {
                cursor_b
            };
            hunks.push(Hunk {
                source_start: s_start,
                source_end: s_end,
                candidate_start: c_start,
                candidate_end: c_end,
            });
            *del_start = None;
            *ins_start = None;
        }
    };

    for &op in ops {
        match op {
            EditOp::Equal => {
                flush(
                    &mut hunks,
                    &mut del_start,
                    del_end,
                    &mut ins_start,
                    ins_end,
                    cursor_a,
                    cursor_b,
                );
                cursor_a += 1;
                cursor_b += 1;
            }
            EditOp::Delete(idx) => {
                if del_start.is_none() {
                    del_start = Some(idx);
                }
                del_end = idx + 1;
                cursor_a = idx + 1;
            }
            EditOp::Insert(idx) => {
                if ins_start.is_none() {
                    ins_start = Some(idx);
                }
                ins_end = idx + 1;
                cursor_b = idx + 1;
            }
        }
    }
    flush(
        &mut hunks,
        &mut del_start,
        del_end,
        &mut ins_start,
        ins_end,
        cursor_a,
        cursor_b,
    );
    hunks
}

fn collapse_moves(
    hunks: &[Hunk],
    source: &[LexicalToken],
    candidate: &[LexicalToken],
) -> Vec<LiteralTokenChange> {
    let mut consumed_adds = vec![false; hunks.len()];
    let mut moved_pair: Vec<Option<usize>> = vec![None; hunks.len()];

    for (i, left) in hunks.iter().enumerate() {
        let is_pure_missing =
            left.source_start < left.source_end && left.candidate_start == left.candidate_end;
        if !is_pure_missing {
            continue;
        }
        for (j, right) in hunks.iter().enumerate() {
            if consumed_adds[j] {
                continue;
            }
            let is_pure_added = right.source_start == right.source_end
                && right.candidate_start < right.candidate_end;
            if is_pure_added
                && tokens_equal(
                    &source[left.source_start..left.source_end],
                    &candidate[right.candidate_start..right.candidate_end],
                )
            {
                consumed_adds[j] = true;
                moved_pair[i] = Some(j);
                break;
            }
        }
    }

    let mut changes = Vec::new();
    for (i, hunk) in hunks.iter().enumerate() {
        if consumed_adds[i] {
            continue;
        }
        if let Some(add_idx) = moved_pair[i] {
            let target = &hunks[add_idx];
            changes.push(LiteralTokenChange::Moved {
                source_at: source[hunk.source_start].at,
                candidate_at: candidate[target.candidate_start].at,
            });
            continue;
        }
        let has_source = hunk.source_start < hunk.source_end;
        let has_candidate = hunk.candidate_start < hunk.candidate_end;
        match (has_source, has_candidate) {
            (true, true) => changes.push(LiteralTokenChange::Altered {
                source_at: source[hunk.source_start].at,
                candidate_at: candidate[hunk.candidate_start].at,
            }),
            (true, false) => changes.push(LiteralTokenChange::Missing {
                source_at: source[hunk.source_start].at,
            }),
            (false, true) => changes.push(LiteralTokenChange::Added {
                candidate_at: candidate[hunk.candidate_start].at,
            }),
            (false, false) => {}
        }
    }
    changes
}

fn tokens_equal(left: &[LexicalToken], right: &[LexicalToken]) -> bool {
    left.len() == right.len() && left.iter().zip(right.iter()).all(|(l, r)| l.text == r.text)
}

#[cfg(test)]
#[path = "alignment_tests.rs"]
mod tests;
