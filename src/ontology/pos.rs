//! Turning byte offsets into 1-based lines and columns (spec 01, How, Positions).

use std::ops::Range;

/// A 1-based position in a file: the line, and the column counted in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    /// The 1-based line.
    pub line: usize,
    /// The 1-based column, counted in characters (not bytes).
    pub column: usize,
}

impl Pos {
    /// Line 1, column 1: where a diagnostic about the whole file points.
    pub const START: Pos = Pos { line: 1, column: 1 };
}

/// Maps byte offsets of one source text to [`Pos`].
#[derive(Debug)]
pub(crate) struct LineIndex<'a> {
    source: &'a str,
    /// Byte offset where each line starts.
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    /// Indexes the line starts of `source`.
    pub(crate) fn new(source: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            source
                .bytes()
                .enumerate()
                .filter(|&(_, byte)| byte == b'\n')
                .map(|(index, _)| index + 1),
        );
        LineIndex { source, starts }
    }

    /// The position of byte `offset`; an offset past the end maps to the end of the text, and
    /// one inside a character to that character.
    pub(crate) fn pos(&self, offset: usize) -> Pos {
        let offset = offset.min(self.source.len());
        let line = match self.starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index - 1,
        };
        let start = self.starts[line];
        let column = self
            .source
            .get(start..)
            .map(|rest| {
                rest.char_indices()
                    .take_while(|&(index, _)| start + index < offset)
                    .count()
            })
            .unwrap_or(0);
        Pos {
            line: line + 1,
            column: column + 1,
        }
    }

    /// The position where `span` starts.
    pub(crate) fn span_start(&self, span: &Range<usize>) -> Pos {
        self.pos(span.start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_map_to_lines_and_columns() {
        let index = LineIndex::new("ab\ncd\n\nef");
        assert_eq!(index.pos(0), Pos { line: 1, column: 1 });
        assert_eq!(index.pos(1), Pos { line: 1, column: 2 });
        assert_eq!(index.pos(3), Pos { line: 2, column: 1 });
        assert_eq!(index.pos(6), Pos { line: 3, column: 1 });
        assert_eq!(index.pos(8), Pos { line: 4, column: 2 });
        assert_eq!(index.pos(100), Pos { line: 4, column: 3 });
    }

    #[test]
    fn columns_count_characters_not_bytes() {
        // "é" is two bytes; the `x` after it is the third character.
        let source = "aé x";
        let index = LineIndex::new(source);
        let offset = source.find('x').unwrap();
        assert_eq!(offset, 4);
        assert_eq!(index.pos(offset), Pos { line: 1, column: 4 });
    }

    #[test]
    fn empty_source_is_line_one() {
        assert_eq!(LineIndex::new("").pos(0), Pos::START);
    }
}
