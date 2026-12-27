//! Following a line of a text through changes to it.

use crate::{ChangeSet, RopeSlice, line_ending::line_end_char_index};

/// Where the line `line` of `old` is in `new`, the text after `changes`. Returns `None` if it was
/// deleted.
///
/// A line goes where its first character that isn't whitespace goes, so splitting it keeps the
/// start, and a line that is inserted above pushes it down.
pub fn track_line(
    old: RopeSlice,
    new: RopeSlice,
    changes: &ChangeSet,
    line: usize,
) -> Option<usize> {
    if line >= old.len_lines() {
        return None;
    }
    let line_start = old.line_to_char(line);
    let next_line_start = old.line_to_char(line + 1);
    let line_end = line_end_char_index(&old, line);
    let content = old.slice(line_start..line_end);
    let position = line_start
        + content
            .chars()
            .position(|ch| !ch.is_whitespace())
            .unwrap_or(content.len_chars());

    // How much the changes before the position insert and delete.
    let (mut inserted, mut deleted) = (0, 0);
    for (from, to, text) in changes.changes_iter() {
        let text = text.filter(|text| !text.is_empty());
        let text_len = text.as_ref().map_or(0, |text| text.chars().count());
        if to <= position {
            inserted += text_len;
            deleted += to - from;
            continue;
        }
        if from > position {
            break;
        }

        if let Some(line) = find_moved(content, new, changes) {
            return Some(line);
        }
        let new_from = from + inserted - deleted;
        let first = new.char_to_line(new_from);
        if text_len == 0 {
            let is_gone = from <= line_start && next_line_start <= to;
            return (!is_gone).then_some(first);
        }
        // The lines were rewritten, so this is a guess.
        let last = new.char_to_line(new_from + text_len - 1);
        return Some((first + line - old.char_to_line(from)).min(last));
    }
    Some(new.char_to_line(position + inserted - deleted))
}

/// The line of `new` with the same content as `line`, apart from indentation, among those that
/// `changes` insert.
fn find_moved(line: RopeSlice, new: RopeSlice, changes: &ChangeSet) -> Option<usize> {
    let line = line.to_string();
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (mut inserted, mut deleted) = (0, 0);
    for (from, to, text) in changes.changes_iter() {
        if let Some(text) = text {
            let start = from + inserted - deleted;
            let mut offset = 0;
            for new_line in text.split_inclusive('\n') {
                if new_line.trim() == line {
                    return Some(new.char_to_line(start + offset));
                }
                offset += new_line.chars().count();
            }
            inserted += offset;
        }
        deleted += to - from;
    }
    None
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{Change, Rope, Transaction, diff::compare_ropes};

    fn track(text: &str, changes: &[(usize, usize, &str)], line: usize) -> Option<usize> {
        let old = Rope::from(text);
        let changes = changes.iter().map(|&(from, to, text)| -> Change {
            (from, to, (!text.is_empty()).then(|| text.into()))
        });
        let transaction = Transaction::change(&old, changes);
        let mut new = old.clone();
        assert!(transaction.apply(&mut new));
        track_line(old.slice(..), new.slice(..), transaction.changes(), line)
    }

    #[test]
    fn changes_above_move_a_line() {
        assert_eq!(track("a\nb\nc\n", &[(0, 0, "é\n\n")], 2), Some(4));
        assert_eq!(track("a\nb\nc\n", &[(0, 2, "")], 2), Some(1));
        assert_eq!(track("a\r\nb\r\n", &[(1, 1, "\r\nx")], 1), Some(2));
        assert_eq!(track("a\nb", &[(0, 0, "x\n"), (1, 1, "\ny")], 1), Some(3));
    }

    #[test]
    fn changes_below_do_not_move_a_line() {
        assert_eq!(track("a\nb\n", &[(1, 1, "\nx")], 0), Some(0));
        assert_eq!(track("a\nb\n", &[(2, 4, "")], 0), Some(0));
    }

    #[test]
    fn inserting_at_the_start_of_a_line_moves_it() {
        assert_eq!(track("a\n  b\n", &[(2, 2, "x\n")], 1), Some(2));
        assert_eq!(track("a\n  b\n", &[(4, 4, "\n  ")], 1), Some(2));
        assert_eq!(track("a\n  b\n", &[(4, 4, "x")], 1), Some(1));
    }

    #[test]
    fn splitting_a_line_keeps_its_start() {
        assert_eq!(track("one two\n", &[(3, 4, "\n")], 0), Some(0));
    }

    #[test]
    fn deleting_a_line_loses_it() {
        assert_eq!(track("a\nb\nc\n", &[(2, 4, "")], 1), None);
        assert_eq!(track("a\nb\nc\n", &[(0, 6, "")], 1), None);
        // The last line, without a line ending.
        assert_eq!(track("a\nb", &[(1, 3, "")], 1), None);
    }

    #[test]
    fn deleting_a_part_of_a_line_keeps_it() {
        assert_eq!(track("a\nb c\n", &[(2, 4, "")], 1), Some(1));
        assert_eq!(track("a\nb\nc\n", &[(2, 3, "")], 1), Some(1));
        // Joined with the line above.
        assert_eq!(track("a\nb c\n", &[(1, 4, "")], 1), Some(0));
    }

    #[test]
    fn rewriting_a_line_keeps_it() {
        assert_eq!(track("a\nb\nc\n", &[(2, 4, "x\n")], 1), Some(1));
        assert_eq!(track("a\nb\nc\n", &[(0, 6, "x\ny\nz\n")], 2), Some(2));
        assert_eq!(track("a\nb\nc\n", &[(0, 6, "x\n")], 2), Some(0));
    }

    #[test]
    fn a_line_is_found_where_it_moved() {
        assert_eq!(track("a\nb\nc\n", &[(0, 2, ""), (4, 4, "a\n")], 0), Some(1));
        assert_eq!(track("a\nb\n", &[(0, 4, "x\n\tb\na\n")], 1), Some(1));
    }

    #[test]
    fn a_line_is_followed_through_a_comparison() {
        let old = Rope::from("one\ntwo\nthree\n");
        let new = Rope::from("zero\none\nTWO\nthree\n");
        let changes = compare_ropes(&old, &new);
        let lines = (0..3)
            .map(|line| track_line(old.slice(..), new.slice(..), changes.changes(), line))
            .collect::<Vec<_>>();
        assert_eq!(lines, [Some(1), Some(2), Some(3)]);
    }

    #[test]
    fn unknown_lines_are_lost() {
        assert_eq!(track("a\n", &[(0, 0, "x")], 5), None);
        assert_eq!(track("", &[(0, 0, "x")], 0), Some(0));
    }
}
