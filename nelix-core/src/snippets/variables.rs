//! The variables that a snippet can use, such as `$TM_FILENAME`.

use std::borrow::Cow;
use std::path::Path;

use ropey::RopeSlice;

use crate::chars::char_is_word;
use crate::line_ending::line_end_char_index;

/// A variable from the [LSP specification].
///
/// [LSP specification]: https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#variables
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variable {
    SelectedText,
    CurrentLine,
    CurrentWord,
    LineIndex,
    LineNumber,
    Filename,
    FilenameBase,
    Directory,
    Filepath,
}

/// Where a snippet is inserted, which decides the values of its variables.
#[derive(Debug, Clone, Copy)]
pub struct Surroundings<'a> {
    /// The document before the snippet is inserted.
    pub text: RopeSlice<'a>,
    pub cursor_char: usize,
    pub path: Option<&'a Path>,
}

#[cfg(test)]
impl Surroundings<'_> {
    /// An empty document without a path.
    pub(super) fn test() -> Self {
        Self {
            text: "".into(),
            cursor_char: 0,
            path: None,
        }
    }
}

impl Variable {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "TM_SELECTED_TEXT" => Self::SelectedText,
            "TM_CURRENT_LINE" => Self::CurrentLine,
            "TM_CURRENT_WORD" => Self::CurrentWord,
            "TM_LINE_INDEX" => Self::LineIndex,
            "TM_LINE_NUMBER" => Self::LineNumber,
            "TM_FILENAME" => Self::Filename,
            "TM_FILENAME_BASE" => Self::FilenameBase,
            "TM_DIRECTORY" => Self::Directory,
            "TM_FILEPATH" => Self::Filepath,
            _ => return None,
        })
    }

    /// Returns `None` if the variable has no value here, so that its default is used.
    pub(super) fn resolve<'a>(self, at: Surroundings<'a>) -> Option<Cow<'a, str>> {
        let Surroundings {
            text,
            cursor_char,
            path,
        } = at;
        let line = text.char_to_line(cursor_char);
        match self {
            // Snippets come from completions. Typing doesn't replace the selection in Nelix, so
            // the selected text stays in the document and inserting it would repeat it.
            Self::SelectedText => None,
            Self::CurrentLine => {
                let end = line_end_char_index(&text, line);
                Some(text.slice(text.line_to_char(line)..end).into())
            }
            Self::CurrentWord => {
                let before = text.chars_at(cursor_char).reversed();
                let start = cursor_char - before.take_while(|&c| char_is_word(c)).count();
                let after = text.chars_at(cursor_char);
                let end = cursor_char + after.take_while(|&c| char_is_word(c)).count();
                (start != end).then(|| text.slice(start..end).into())
            }
            Self::LineIndex => Some(line.to_string().into()),
            Self::LineNumber => Some((line + 1).to_string().into()),
            Self::Filename => Some(path?.file_name()?.to_string_lossy()),
            Self::FilenameBase => Some(path?.file_stem()?.to_string_lossy()),
            Self::Directory => Some(path?.parent()?.to_string_lossy()),
            Self::Filepath => Some(path?.to_string_lossy()),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn resolve(name: &str, text: &str, cursor_char: usize, path: Option<&Path>) -> Option<String> {
        let at = Surroundings {
            text: text.into(),
            cursor_char,
            path,
        };
        let variable = Variable::from_name(name).expect("a known variable");
        variable.resolve(at).map(Cow::into_owned)
    }

    #[test]
    fn parts_of_the_path() {
        let directory = Path::new("some").join("folder");
        let path = directory.join("é.test.rs");
        let resolve = |name| resolve(name, "", 0, Some(&path));
        assert_eq!(resolve("TM_FILENAME").unwrap(), "é.test.rs");
        assert_eq!(resolve("TM_FILENAME_BASE").unwrap(), "é.test");
        assert_eq!(
            resolve("TM_DIRECTORY").unwrap(),
            directory.to_str().unwrap()
        );
        assert_eq!(resolve("TM_FILEPATH").unwrap(), path.to_str().unwrap());
    }

    #[test]
    fn a_document_without_a_path_has_no_file_name() {
        for name in [
            "TM_FILENAME",
            "TM_FILENAME_BASE",
            "TM_DIRECTORY",
            "TM_FILEPATH",
        ] {
            assert_eq!(resolve(name, "", 0, None), None);
        }
    }

    #[test]
    fn line_at_the_cursor() {
        let cases = [
            ("", 0, "", "0", "1"),
            ("one\r\ntwo é\r\n", 7, "two é", "1", "2"),
            ("one\ntwo", 7, "two", "1", "2"),
            ("one\n", 4, "", "1", "2"),
        ];
        for (text, cursor, line, index, number) in cases {
            let resolve = |name| resolve(name, text, cursor, None).unwrap();
            assert_eq!(resolve("TM_CURRENT_LINE"), line);
            assert_eq!(resolve("TM_LINE_INDEX"), index);
            assert_eq!(resolve("TM_LINE_NUMBER"), number);
        }
    }

    #[test]
    fn word_at_the_cursor() {
        let word = |text, cursor| resolve("TM_CURRENT_WORD", text, cursor, None);
        assert_eq!(word("a héllo b", 7).as_deref(), Some("héllo"));
        assert_eq!(word("a héllo b", 4).as_deref(), Some("héllo"));
        assert_eq!(word("a héllo b", 2).as_deref(), Some("héllo"));
        assert_eq!(word("a  b", 2), None);
        assert_eq!(word("", 0), None);
    }
}
