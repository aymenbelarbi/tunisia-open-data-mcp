//! The text of a page, with a space wherever the page shows a gap.
//!
//! pdf-extract calls an [`OutputDev`] for each character it draws, with its place, and
//! ships one that writes plain text. That one puts a space before a piece of text only when
//! the piece starts further right than the last one ended. A producer that draws the columns
//! of a table from right to left never moves right, so its numbers ran together: the budget
//! bulletin of December 2025 read `14 390,016 030,819 358,0` for three amounts (#615).
//!
//! This one keeps every rule of the library's own, in the same order, and adds two.
//!
//! - Text drawn to the left of the last, on the same line, gets a space when the page shows a
//!   gap between the two. An Arabic word drawn letter by letter also moves left at each step and
//!   shows no gap, so it stays one word.
//! - A run of Arabic is turned round (#570). A producer draws the letters of a run from its left
//!   edge to its right one, so the last letter comes first. The runs of a line go from right to
//!   left in the reports of the ministries, so they already follow each other as they are read.
//!   How a run is turned is said once, in [`tn_mcp_common::reading_order`].

use std::borrow::Cow;
use std::fmt::{self, Write as _};

use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use tn_mcp_common::{facing_brackets, reading_order, signs_in_arabic};

/// The share of the type size from which a distance between two pieces is a gap: the
/// library's own threshold.
const GAP: f64 = 0.1;

/// The least width of a letter, as a share of the type size. A narrower sign without a letter is
/// a dot or a vowel mark that the font draws by itself: 0.125 in the monthly budget bulletins,
/// where the narrowest letter without a name has 0.189 and a thin space 0.2.
const A_LETTER: f64 = 0.15;

/// What stands for a letter that its font does not name.
const NAMELESS: &str = "\u{FFFD}";

/// How far to the right of a run its next piece may start, as a share of the type size: the
/// space between two words of a line, also of one that is stretched to its margins.
const WORD_SPACE: f64 = 1.0;

/// The text of one page, written as the page is read and kept to at most `cap` bytes.
///
/// A font's character map can turn one glyph into a very long string, and a content stream
/// can draw a hundred thousand glyphs in a few bytes, so the text of a page is the product
/// of the two: 1.96 GB from a 1,151-byte file (#208). The write that would pass the cap
/// fails, and pdf-extract stops the page there.
pub(crate) struct PageText {
    text: String,
    cap: usize,
    /// Whether the text was cut at the cap.
    pub(crate) stopped: bool,
    /// Whether the next character starts a piece: one string of the page's content.
    starting: bool,
    /// The left edge of the last letter, and the right edge and baseline of the last character.
    last_x: f64,
    last_end: f64,
    last_y: f64,
    /// Where the visible characters of the last piece started, or of the last run when that was
    /// Arabic.
    last_left: Option<f64>,
    /// Where the text of the last run begins, unless that was Arabic.
    last_at: Option<usize>,
    /// The last gap inside that run.
    last_gap: Option<Gap>,
    run: Run,
    /// Where the line being drawn begins in the text, and whether it has a run of Arabic.
    line_at: usize,
    arabic_line: bool,
    /// Whether a run was put in another order than the file's.
    turned: bool,
}

/// A page read to its end.
pub(crate) struct Finished {
    pub(crate) text: String,
    /// Whether the text was cut at the cap.
    pub(crate) stopped: bool,
    /// Whether some of it is in another order than in the file.
    pub(crate) turned: bool,
}

/// The run being drawn: pieces of which each starts to the right of the last, with no more than a
/// word's space between them. They may overlap, as a vowel mark does with the letter after it.
#[derive(Default)]
struct Run {
    /// Where its text begins in [`PageText::text`].
    at: usize,
    /// The left edge of the run before it, when this one was drawn to the left of that one on
    /// the same line.
    before: Option<f64>,
    /// Its visible characters: the left edge of the first and the right edge of the last.
    edges: Option<(f64, f64)>,
    /// The type size of its first piece on the page.
    size: f64,
    /// How many of its pieces are complete.
    pieces: usize,
    /// The right edge of the first piece, and the left edge of the last.
    first_right: Option<f64>,
    last_left: Option<f64>,
    /// The left edge of the piece being drawn.
    piece_left: Option<f64>,
    /// The last gap between two of its characters.
    gap: Option<Gap>,
}

/// A gap between two characters of a run.
#[derive(Clone, Copy)]
struct Gap {
    /// Where the character after it begins in the text: of the run while that is drawn, and then of
    /// the page.
    at: usize,
    /// The right edge of the character before it, and the left edge of the one after it.
    left: f64,
    right: f64,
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
            last_x: 100_000.0,
            last_end: 100_000.0,
            last_y: 0.0,
            last_left: None,
            last_at: None,
            last_gap: None,
            run: Run::default(),
            line_at: 0,
            arabic_line: false,
            turned: false,
        }
    }

    /// The line is complete, and with it both brackets of a pair that are runs of their own.
    fn end_line_of_page(&mut self) {
        if self.arabic_line {
            let line = self.text.split_off(self.line_at.min(self.text.len()));
            self.text.push_str(&facing_brackets(&line));
        }
        self.arabic_line = false;
    }

    pub(crate) fn finish(mut self) -> Finished {
        self.end_run();
        self.end_line_of_page();
        Finished {
            text: self.text,
            stopped: self.stopped,
            turned: self.turned,
        }
    }

    /// The run is complete: turn it if it is Arabic, and put a space before it when the page
    /// shows a gap between it and the run to its right.
    fn end_run(&mut self) {
        let run = std::mem::take(&mut self.run);
        let drawn = self.text.split_off(run.at.min(self.text.len()));
        if self.fill_gap(&run, &drawn) {
            self.run.at = self.text.len();
            return;
        }
        let read = reading_order(&drawn);
        let arabic = matches!(read, Cow::Owned(_));
        self.arabic_line |= arabic;
        self.turned |= arabic && read != drawn;
        let read = if !self.arabic_line || arabic {
            read
        } else if only_marks(&drawn) {
            Cow::Borrowed("")
        } else if run.before.is_some() && only_signs(&drawn) {
            signs_in_arabic(&drawn).into()
        } else {
            read
        };
        // An Arabic run is one thing with two edges. Of any other, each piece is measured on its
        // own, and only the first can stand to the left of the text before it.
        let (left, right) = if arabic {
            (
                run.edges.map(|(left, _)| left),
                run.edges.map(|(_, right)| right),
            )
        } else {
            (run.last_left, run.first_right)
        };
        if let Some(right) = right {
            let distance = run.before.map(|before| before - right);
            // `2017` drawn as `7` and then, to its left, `201`: a number is read from its left.
            let number_at = self.last_at.filter(|at| {
                !arabic
                    && distance.is_some_and(|d| d.abs() <= run.size * GAP)
                    && self
                        .text
                        .get(*at..)
                        .is_some_and(|end| one_number(&read, end))
            });
            if let Some(at) = number_at
                && self.text.len() + read.len() < self.cap
            {
                self.text.insert_str(at, &read);
                self.last_left = left.or(self.last_left);
                self.run.at = self.text.len();
                return;
            }
            let gap = distance.is_some_and(|d| d > run.size * GAP);
            let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
            let apart = blank(self.text.chars().next_back()) || blank(read.chars().next());
            if gap && !apart && self.text.len() + read.len() < self.cap {
                self.text.push(' ');
            }
        }
        self.last_left = left.or(self.last_left);
        self.last_at = (!arabic).then_some(self.text.len());
        self.last_gap = run.gap.filter(|_| !arabic).map(|gap| Gap {
            at: self.text.len() + gap.at,
            ..gap
        });
        // One sign can stand for many letters, so a turned run can be longer than it was drawn.
        // `write_str` notes when that passes the cap.
        let _ = self.write_str(&read);
        self.run.at = self.text.len();
    }

    /// `75` drawn with room between its digits, and then the comma of `7,5` drawn into that room:
    /// put the sign where the page shows it.
    fn fill_gap(&mut self, run: &Run, drawn: &str) -> bool {
        let sign = drawn.trim();
        let (Some(gap), Some((left, right))) = (self.last_gap, run.edges) else {
            return false;
        };
        let slack = run.size * GAP;
        let in_gap = left >= gap.left - slack && right <= gap.right + slack;
        if run.before.is_none() || !matches!(sign, "," | ".") || !in_gap {
            return false;
        }
        let (Some(start), Some(end)) = (self.text.get(..gap.at), self.text.get(gap.at..)) else {
            return false;
        };
        let start = start.trim_end_matches(' ');
        let digits = start.ends_with(|c: char| c.is_ascii_digit())
            && end.starts_with(|c: char| c.is_ascii_digit());
        if !digits || self.text.len() >= self.cap {
            return false;
        }
        let from = start.len();
        self.text.replace_range(from..gap.at, sign);
        self.last_gap = None;
        true
    }
}

/// Whether two runs that touch are the start and the end of one number.
///
/// No number ends with a comma. A table of the bulletin of December 2018 draws `15,` and then `6`
/// to its left: its writer's program put the decimals of `15,6` on the wrong side.
fn one_number(start: &str, end: &str) -> bool {
    if end.trim_end().ends_with([',', '.']) {
        return false;
    }
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let point = |c: Option<char>| matches!(c, Some(',' | '.'));
    let (mut before, mut after) = (start.chars().rev(), end.chars());
    let (last, first) = (before.next(), after.next());
    (digit(last) && digit(first))
        || (digit(last) && point(first) && digit(after.next()))
        || (point(last) && digit(before.next()) && digit(first))
}

/// What one sign stands for, as its letters would stand on the page.
///
/// A character map gives the letters of a sign for two, such as lam and alef, in the order they
/// are read. The signs around it are in the order they are drawn, so this one is put in it too.
pub(crate) fn as_drawn(sign: &str) -> Cow<'_, str> {
    if sign.chars().nth(1).is_some() {
        reading_order(sign)
    } else {
        Cow::Borrowed(sign)
    }
}

/// Whether a run is vowel marks alone, in codes that only their font knows.
fn only_marks(drawn: &str) -> bool {
    !drawn.is_empty() && drawn.chars().all(|c| matches!(c, '\u{E000}'..='\u{EFFF}'))
}

/// Whether a sign is a vowel mark. Fonts give marks codes of their own as well.
fn floats(sign: &str) -> bool {
    sign.chars()
        .all(|c| matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{E000}'..='\u{F8FF}'))
}

/// Whether a run is brackets and marks alone, which have no direction of their own.
fn only_signs(drawn: &str) -> bool {
    !drawn.chars().any(char::is_alphanumeric)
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
            let same_line = climb <= size * 0.5;
            let ahead = x - self.last_end;
            let goes_on = same_line && x > self.last_x && ahead <= size * WORD_SPACE;
            if !goes_on {
                self.end_run();
            }
            if !same_line {
                self.end_line_of_page();
            }
            if climb > size * 1.5 {
                self.write_char('\n')?;
            }
            if leftward && !same_line {
                self.write_char('\n')?;
            }
            if !same_line {
                self.line_at = self.text.len();
            }
            if x > self.last_end + size * GAP {
                self.write_char(' ')?;
            }
            if !goes_on {
                self.run = Run {
                    at: self.text.len(),
                    before: self.last_left.filter(|_| leftward && same_line),
                    size,
                    ..Run::default()
                };
            }
        }
        if x > self.last_end + size * GAP && self.text.len() > self.run.at {
            self.run.gap = Some(Gap {
                at: self.text.len() - self.run.at,
                left: self.last_end,
                right: x,
            });
        }
        // The font gives this sign no letter. Without a word about it, `البيانات` reads `بانات`.
        let char = if char.is_empty() && width >= A_LETTER {
            NAMELESS
        } else {
            char
        };
        self.write_str(&as_drawn(char))?;
        let end = x + width * font_size * length;
        if !char.trim().is_empty() {
            let (left, _) = self.run.edges.unwrap_or((x, end));
            self.run.edges = Some((left, end));
            self.run.piece_left = self.run.piece_left.or(Some(x));
        }
        self.starting = false;
        // A vowel mark stands over its letter, or a little past the left edge of the next one.
        if !floats(char) {
            self.last_x = x;
        }
        self.last_y = y;
        self.last_end = end;
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        self.starting = true;
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        let run = &mut self.run;
        if let Some(left) = run.piece_left.take() {
            run.last_left = Some(left);
            if run.pieces == 0 {
                run.first_right = run.edges.map(|(_, right)| right);
            }
        }
        run.pieces += 1;
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}
