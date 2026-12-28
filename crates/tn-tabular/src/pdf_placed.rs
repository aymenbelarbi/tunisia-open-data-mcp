//! The text of a page as pieces with their place, for a reader that rebuilds a table (#568).
//!
//! A table in a PDF is an arrangement: nothing in the file says that a number belongs to a column.
//! What the file does say is where each character stands. This module gives that, and nothing
//! more: runs of characters drawn without a jump, each with its left and right edge and its
//! baseline. Which column a number belongs to is decided by whoever knows the table.
//!
//! The rules are those measured on 102 reports against a second reader
//! (`docs/07-reference/RECON-2026-12-27.md` § 6), and the pages come from the same checks and the
//! same parser as [`extract_pdf_pages`](crate::extract_pdf_pages).

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use serde::{Deserialize, Serialize};

use crate::limits::IngestLimits;
use crate::pdf::{Loaded, PdfError, check, load, parser_failed, refused};
use crate::pdf_blocks::{self, Unplaced};
use crate::pdf_text::as_drawn;

/// A run of characters drawn without a jump.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedText {
    /// The characters as they stand, from left to right, without the blanks around them. Arabic
    /// is put in the order it is read by [`tn_mcp_common::reading_order`], once the pieces of a
    /// label are joined.
    pub text: String,
    /// The left edge of the first visible character, in points from the left of the page. A page
    /// whose lines run along its side is turned first, so left is where its lines begin.
    pub left: f64,
    /// The right edge of the last visible character.
    pub right: f64,
    /// The baseline, in points from the bottom of the page.
    pub up: f64,
}

/// One page's pieces, in the order the file draws them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedPage {
    /// The page, from 1.
    pub number: u32,
    /// Its pieces. A page that is a picture has none.
    pub pieces: Vec<PlacedText>,
}

/// The pages asked for, as pieces of text with their place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedPages {
    /// The pages read, in order.
    pub pages: Vec<PlacedPage>,
    /// Pages the document holds in total.
    pub total_pages: usize,
    /// Pages asked for that the parser failed on.
    pub failed_pages: Vec<u32>,
    /// Pages asked for that were left unread, because reading them would cost too much or because
    /// more than [`MAX_PAGES`] were asked for.
    pub skipped_pages: Vec<u32>,
}

/// The most pages one call reads. The longest report read as a table has 38.
pub const MAX_PAGES: usize = 40;

/// What one page may keep, in bytes: about thirty thousand characters. A page of the reports holds
/// two to six thousand.
const PAGE_CAP: usize = 4 << 20;

/// What all the pages of one call may keep.
const DOCUMENT_CAP: usize = 32 << 20;

/// What the reader holds for one character: its place among those already drawn, and its share of
/// a piece.
const CHARACTER_COST: usize = 128;

/// Read the pages numbered `pages`, from 1, as pieces of text with their place.
///
/// Each page is read once, in order, whatever the order asked for; a number past the end is
/// left out. A page the parser fails on is named and the others are read.
///
/// # Errors
///
/// As [`extract_pdf_text`](crate::extract_pdf_text), without [`PdfError::NoTextLayer`]: a page without text has
/// no pieces, and what that means is for the caller to say.
pub fn extract_placed_text(
    bytes: &[u8],
    limits: &IngestLimits,
    pages: &[u32],
) -> Result<PlacedPages, PdfError> {
    let checked = check(bytes, limits)?;
    let wanted: BTreeSet<u32> = pages.iter().copied().collect();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        load(checked).and_then(|loaded| read(loaded, &wanted))
    }))
    .map_err(|_| parser_failed())?
}

fn read(loaded: Loaded, wanted: &BTreeSet<u32>) -> Result<PlacedPages, PdfError> {
    let Loaded {
        mut doc,
        plan,
        mut meter,
    } = loaded;
    let ids = doc.get_pages();
    let mut out = PlacedPages {
        pages: Vec::new(),
        total_pages: ids.len(),
        failed_pages: Vec::new(),
        skipped_pages: Vec::new(),
    };
    let mut spent = 0_usize;
    let known = wanted.iter().filter_map(|n| Some((n, ids.get(n)?)));
    for (index, (number, id)) in known.enumerate() {
        if index >= MAX_PAGES || spent > DOCUMENT_CAP || plan.too_large.contains(number) {
            out.skipped_pages.push(*number);
            continue;
        }
        let blocks = match pdf_blocks::place(&mut doc, *id, &mut meter) {
            Ok(blocks) => blocks,
            Err(Unplaced::Refused(refusal)) => return Err(refused(refusal)),
            Err(Unplaced::Unreadable) => {
                out.failed_pages.push(*number);
                continue;
            }
        };
        // As in the text reader: a page the parser panics on costs that page alone.
        let draw = |page: &mut Pieces| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                pdf_extract::output_doc_page(&doc, page, *number)
            }))
        };
        let mut page = Pieces::default();
        let mut outcome = draw(&mut page);
        spent = spent.saturating_add(page.spent);
        if let Some(turn) = page.sideways()
            && matches!(outcome, Ok(Ok(())))
        {
            page = Pieces {
                turn,
                ..Pieces::default()
            };
            outcome = draw(&mut page);
            spent = spent.saturating_add(page.spent);
        }
        blocks.undo(&mut doc);
        if page.stopped {
            out.skipped_pages.push(*number);
        } else if matches!(outcome, Ok(Ok(()))) {
            out.pages.push(PlacedPage {
                number: *number,
                pieces: page.finish(),
            });
        } else {
            out.failed_pages.push(*number);
        }
    }
    Ok(out)
}

/// Places on a page, by the square point around each.
type Places = HashMap<(u64, u64), Vec<(f64, f64)>>;

/// How a page is held to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Turn {
    #[default]
    AsItIs,
    /// Its lines run up the sheet.
    Up,
    /// Its lines run down the sheet.
    Down,
}

/// The pieces of a page as it is drawn.
#[derive(Default)]
struct Pieces {
    turn: Turn,
    /// The left, lower, right and upper edge of the sheet.
    sheet: (f64, f64, f64, f64),
    /// How many visible characters run up the sheet, how many down, and how many there are.
    running: (usize, usize, usize),
    done: Vec<Run>,
    /// Where each visible character was drawn.
    drawn: HashMap<String, Places>,
    spent: usize,
    /// Whether the page passed [`PAGE_CAP`].
    stopped: bool,
}

struct Run {
    text: String,
    left: f64,
    right: f64,
    up: f64,
    /// Where the pen stands after the last character, a blank included.
    pen: f64,
}

/// Two characters belong to one piece when the second starts where the pen stood, give or take
/// this share of its width.
const JUMP: f64 = 0.35;

/// How far two baselines of one piece may lie apart, in points.
const CLIMB: f64 = 0.6;

/// How far apart two drawings of one character may lie and still be one bold character: a quarter
/// of its width, but between these bounds, in points.
const TWICE: (f64, f64) = (0.3, 1.0);

/// The same across the line.
const TWICE_UP: f64 = 0.8;

impl Pieces {
    /// How to turn a page most of whose characters run along its side.
    fn sideways(&self) -> Option<Turn> {
        let (up, down, all) = self.running;
        if up * 2 > all {
            Some(Turn::Up)
        } else if down * 2 > all {
            Some(Turn::Down)
        } else {
            None
        }
    }

    /// Where a point of the sheet stands once the page is turned.
    fn turned(&self, x: f64, up: f64) -> (f64, f64) {
        let (left, lower, right, upper) = self.sheet;
        match self.turn {
            Turn::AsItIs => (x, up),
            Turn::Up => (up - lower, right - x),
            Turn::Down => (upper - up, x - left),
        }
    }

    /// Whether this character already stands here, and note it if not.
    fn again(&mut self, char: &str, x: f64, up: f64, width: f64) -> bool {
        let near = (0.25 * width).clamp(TWICE.0, TWICE.1);
        let places = self.drawn.entry(char.to_owned()).or_default();
        let (column, row) = (x.round(), up.round());
        let known = [-1.0, 0.0, 1.0].iter().any(|across| {
            [-1.0, 0.0, 1.0].iter().any(|along| {
                places
                    .get(&square(column + across, row + along))
                    .is_some_and(|here| {
                        here.iter()
                            .any(|(a, b)| (x - a).abs() <= near && (up - b).abs() <= TWICE_UP)
                    })
            })
        });
        if !known {
            places.entry(square(column, row)).or_default().push((x, up));
        }
        known
    }

    fn finish(self) -> Vec<PlacedText> {
        self.done
            .into_iter()
            .filter_map(|run| {
                let text = run.text.trim();
                (!text.is_empty()).then(|| PlacedText {
                    text: text.to_owned(),
                    left: hundredth(run.left),
                    right: hundredth(run.right),
                    up: hundredth(run.up),
                })
            })
            .collect()
    }
}

/// A square of one point, as a key. Zero has two spellings and gets one.
fn square(column: f64, row: f64) -> (u64, u64) {
    ((column + 0.0).to_bits(), (row + 0.0).to_bits())
}

fn hundredth(points: f64) -> f64 {
    (points * 100.0).round() / 100.0
}

impl OutputDev for Pieces {
    fn begin_page(
        &mut self,
        _page_num: u32,
        media_box: &MediaBox,
        _art_box: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.sheet = (media_box.llx, media_box.lly, media_box.urx, media_box.ury);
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
        self.spent = self
            .spent
            .saturating_add(CHARACTER_COST)
            .saturating_add(char.len());
        if self.spent > PAGE_CAP {
            self.stopped = true;
            return Err(fmt::Error.into());
        }
        let (x, up) = self.turned(trm.m31, trm.m32);
        let width = width * font_size * trm.m11.hypot(trm.m12);
        if !(x.is_finite() && up.is_finite() && width.is_finite()) {
            return Ok(());
        }
        let visible = !char.trim().is_empty();
        if visible {
            let along_the_side = trm.m12.abs() > trm.m11.abs();
            self.running.0 += usize::from(along_the_side && trm.m12 > 0.0);
            self.running.1 += usize::from(along_the_side && trm.m12 < 0.0);
            self.running.2 += 1;
        }
        if visible && self.again(char, x, up, width) {
            return Ok(());
        }
        let end = x + width;
        match self.done.last_mut().filter(|run| {
            (up - run.up).abs() <= CLIMB && (x - run.pen).abs() <= JUMP * width.max(1.0)
        }) {
            Some(run) => {
                if visible && run.text.trim().is_empty() {
                    run.left = x;
                }
                run.text.push_str(&as_drawn(char));
                if visible {
                    run.right = end;
                }
                run.pen = end;
            }
            None => self.done.push(Run {
                text: as_drawn(char).into_owned(),
                left: x,
                right: end,
                up,
                pen: end,
            }),
        }
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}
