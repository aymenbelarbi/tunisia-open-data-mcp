//! The text of a page, with a space wherever the page shows a gap.
//!
//! pdf-extract calls an [`OutputDev`] for each character it draws, with its place, and
//! ships one that writes plain text. That one puts a space before a piece of text only when
//! the piece starts further right than the last one ended. A producer that draws the columns
//! of a table from right to left never moves right, so its numbers ran together: the budget
//! bulletin of December 2025 read `14 390,016 030,819 358,0` for three amounts (#615).
//!
//! This one keeps every rule of the library's own, in the same order, and adds one: a piece
//! drawn to the left of the last one, on the same line, gets a space when the page shows a
//! gap between the two. An Arabic word drawn letter by letter also moves left at each step
//! and shows no gap, so it stays one word.

use std::fmt::{self, Write as _};

use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};

/// The share of the type size from which a distance between two pieces is a gap: the
/// library's own threshold.
const GAP: f64 = 0.1;

/// The text of one page, written as the page is read and kept to at most `cap` bytes.
///
/// A font's character map can turn one glyph into a very long string, and a content stream
/// can draw a hundred thousand glyphs in a few bytes, so the text of a page is the product
/// of the two: 1.96 GB from a 1,151-byte file (#208). The write that would pass the cap
/// fails, and pdf-extract stops the page there.
pub(crate) struct PageText {
    pub(crate) text: String,
    cap: usize,
    /// Whether the text was cut at the cap.
    pub(crate) stopped: bool,
    /// Whether the next character starts a piece: one string of the page's content.
    starting: bool,
    last_end: f64,
    last_y: f64,
    /// Where the visible characters of the last piece started.
    last_left: Option<f64>,
    piece: Piece,
}

/// The piece being drawn.
#[derive(Default)]
struct Piece {
    /// Where its text begins in [`PageText::text`].
    at: usize,
    /// The left edge of the piece before it, when this one was drawn to the left of that
    /// one on the same line.
    before: Option<f64>,
    /// Its visible characters: the left edge of the first and the right edge of the last.
    edges: Option<(f64, f64)>,
    /// Its type size on the page.
    size: f64,
}

impl PageText {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            text: String::new(),
            cap,
            stopped: false,
            starting: false,
            // The library's starting point: far right of any page, so that the first piece
            // counts as a new line.
            last_end: 100_000.0,
            last_y: 0.0,
            last_left: None,
            piece: Piece::default(),
        }
    }
}

impl fmt::Write for PageText {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let room = self.cap.saturating_sub(self.text.len());
        if s.len() <= room {
            self.text.push_str(s);
            return Ok(());
        }
        let mut end = room;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        self.text.push_str(s.get(..end).unwrap_or_default());
        self.stopped = true;
        Err(fmt::Error)
    }
}

impl OutputDev for PageText {
    fn begin_page(
        &mut self,
        _page_num: u32,
        _media_box: &MediaBox,
        _art_box: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        char: &str,
    ) -> Result<(), OutputError> {
        // Along the line of type and across it, so that a table turned on its side is read
        // like an upright one. For upright type these are x and y.
        let length = trm.m11.hypot(trm.m12);
        let (cos, sin) = if length > 0.0 {
            (trm.m11 / length, trm.m12 / length)
        } else {
            (1.0, 0.0)
        };
        let x = trm.m31 * cos + trm.m32 * sin;
        let y = trm.m32 * cos - trm.m31 * sin;
        // The type size on the page: the side of the square of the same area as one unit of
        // type, which is what the library compares distances with.
        let size = font_size * (trm.m11 * trm.m22 - trm.m12 * trm.m21).abs().sqrt();
        if self.starting {
            let climb = (y - self.last_y).abs();
            let leftward = x < self.last_end;
            if climb > size * 1.5 {
                self.write_char('\n')?;
            }
            if leftward && climb > size * 0.5 {
                self.write_char('\n')?;
            }
            if x > self.last_end + size * GAP {
                self.write_char(' ')?;
            }
            let beside = leftward && climb <= size * 0.5;
            self.piece = Piece {
                at: self.text.len(),
                before: self.last_left.filter(|_| beside),
                edges: None,
                size,
            };
        }
        self.write_str(char)?;
        let end = x + width * font_size * length;
        if !char.trim().is_empty() {
            let (left, _) = self.piece.edges.unwrap_or((x, end));
            self.piece.edges = Some((left, end));
        }
        self.starting = false;
        self.last_y = y;
        self.last_end = end;
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        self.starting = true;
        Ok(())
    }

    /// The piece is complete, so its right edge is known: put a space before it when the
    /// page shows a gap between it and the piece to its right.
    fn end_word(&mut self) -> Result<(), OutputError> {
        let Some((left, right)) = self.piece.edges.take() else {
            return Ok(());
        };
        let gap = self
            .piece
            .before
            .is_some_and(|before| before - right > self.piece.size * GAP);
        let at = self.piece.at;
        let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let apart = blank(self.text.get(..at).and_then(|t| t.chars().next_back()))
            || blank(self.text.get(at..).and_then(|t| t.chars().next()));
        if gap && !apart && self.text.len() < self.cap {
            self.text.insert(at, ' ');
        }
        self.last_left = Some(left);
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}
