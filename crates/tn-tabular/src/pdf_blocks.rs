//! Blocks of a page (form XObjects), rewritten so that their text comes out where they are drawn.
//!
//! A page can draw a block of content kept in an object of its own: `q 1 0 0 1 100 400 cm /T1 Do Q`.
//! The block has its own coordinates, and the page's matrix and the block's `/Matrix` say where
//! they lie (ISO 32000-1, 8.10). pdf-extract 0.12.1 reads the block and ignores both, so each
//! block's text comes out as if it stood at the page's corner. It also keeps one table of fonts for
//! the page, by name: when two blocks each call a different font `F1`, the second is read with the
//! letters of the first. The monthly energy report draws every table inside such a block.
//!
//! The document is corrected in memory: each block drawn is replaced by a copy that starts with its
//! own place and whose fonts have names of their own. `tests/pdf_placed.rs` holds a test for each
//! fault, and this module can go when pdf-extract places blocks itself.

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::pdf_guard::{Meter, Refusal};

/// How deep a block may stand inside other blocks. The guard has already refused one that draws
/// itself.
const MAX_DEPTH: usize = 16;

/// How far up the page tree resources are looked for. The guard has already refused a loop.
const MAX_PARENTS: usize = 64;

/// Why a page's blocks were not placed.
#[derive(Debug)]
pub(crate) enum Unplaced {
    /// The copies would pass the budget.
    Refused(Refusal),
    /// The content of the page or of a block cannot be read, so where its text stands is unknown.
    Unreadable,
}

impl From<Refusal> for Unplaced {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<lopdf::Error> for Unplaced {
    fn from(_: lopdf::Error) -> Self {
        Self::Unreadable
    }
}

/// What [`place`] put into the document, to be taken out again once the page is read.
#[derive(Debug, Default)]
pub(crate) struct Placed {
    /// The page as it was, when it was rewritten.
    original: Option<(ObjectId, Object)>,
    added: Vec<ObjectId>,
}

impl Placed {
    /// Put the page back as it was.
    pub(crate) fn undo(self, doc: &mut Document) {
        for id in self.added {
            doc.objects.remove(&id);
        }
        if let Some((id, page)) = self.original {
            doc.objects.insert(id, page);
        }
    }
}

/// Rewrite `page` so that each block it draws stands in its place, under fonts of its own.
///
/// Each copy is charged to `meter` before it is kept: a page can draw one block thousands of
/// times.
pub(crate) fn place(
    doc: &mut Document,
    page: ObjectId,
    meter: &mut Meter,
) -> Result<Placed, Unplaced> {
    let resources = dictionary(doc, inherited(doc, page, b"Resources").as_ref());
    if !draws_blocks(doc, &resources) {
        return Ok(Placed::default());
    }
    let content = doc.get_page_content(page)?;
    let original = doc.get_object(page)?.clone();
    let mut placer = Placer {
        doc,
        meter,
        blocks: 0,
        added: Vec::new(),
    };
    let rewritten = placer.rewrite(&content, &resources, IDENTITY, "", 0);
    let mut added = placer.added;
    let put = || -> Result<(), Unplaced> {
        let (content, resources) = rewritten?;
        let stream = doc.add_object(Stream::new(Dictionary::new(), content));
        added.push(stream);
        let entries = doc.get_object_mut(page)?.as_dict_mut()?;
        entries.set("Contents", stream);
        entries.set("Resources", resources);
        Ok(())
    };
    let outcome = put();
    let placed = Placed {
        original: Some((page, original)),
        added,
    };
    match outcome {
        Ok(()) => Ok(placed),
        Err(error) => {
            placed.undo(doc);
            Err(error)
        }
    }
}

/// A transformation matrix, `[a b c d e f]`.
type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `first`, then `then`.
fn compose(first: Matrix, then: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = first;
    let [p, q, r, s, t, u] = then;
    [
        a * p + b * r,
        a * q + b * s,
        c * p + d * r,
        c * q + d * s,
        e * p + f * r + t,
        e * q + f * s + u,
    ]
}

/// Six numbers as a matrix; anything else is none.
fn matrix(numbers: &[Object]) -> Option<Matrix> {
    let numbers: Vec<f64> = numbers
        .iter()
        .map(|n| n.as_float().ok().map(f64::from))
        .collect::<Option<_>>()?;
    numbers.try_into().ok()
}

struct Placer<'a> {
    doc: &'a mut Document,
    meter: &'a mut Meter,
    /// Copies made so far on this page; each takes the next number.
    blocks: usize,
    added: Vec<ObjectId>,
}

impl Placer<'_> {
    /// The content and the resources to use in its place: fonts under `prefix`, every block drawn
    /// replaced by a placed copy.
    fn rewrite(
        &mut self,
        content: &[u8],
        resources: &Dictionary,
        base: Matrix,
        prefix: &str,
        depth: usize,
    ) -> Result<(Vec<u8>, Dictionary), Unplaced> {
        if depth > MAX_DEPTH {
            return Err(Unplaced::Unreadable);
        }
        let mut content = Content::decode(content)?;
        let drawn = dictionary(self.doc, resources.get(b"XObject").ok());
        let fonts = dictionary(self.doc, resources.get(b"Font").ok());
        let mut placed = drawn.clone();
        let mut current = base;
        let mut saved = Vec::new();
        for operation in &mut content.operations {
            match operation.operator.as_str() {
                "q" => saved.push(current),
                "Q" => current = saved.pop().unwrap_or(current),
                "cm" => {
                    let step = matrix(&operation.operands).ok_or(Unplaced::Unreadable)?;
                    current = compose(step, current);
                }
                "Tf" => {
                    if let Some(Object::Name(name)) = operation.operands.first_mut() {
                        *name = renamed(prefix, name);
                    }
                }
                "Do" => {
                    let Some(Object::Name(name)) = operation.operands.first() else {
                        continue;
                    };
                    let Some(block) = self.block(drawn.get(name).ok()) else {
                        continue;
                    };
                    let copy = self.copy(&block, resources, current, depth)?;
                    let name = format!("TnBlock{}", self.blocks);
                    placed.set(name.as_bytes().to_vec(), copy);
                    operation.operands = vec![Object::Name(name.into_bytes())];
                }
                _ => {}
            }
        }
        if depth > 0 {
            let base = base.iter().map(|n| real(*n)).collect();
            content.operations.insert(0, Operation::new("cm", base));
        }
        let mut under = resources.clone();
        let mut own = Dictionary::new();
        for (name, font) in &fonts {
            own.set(renamed(prefix, name), font.clone());
        }
        under.set("Font", own);
        under.set("XObject", placed);
        Ok((content.encode()?, under))
    }

    /// The form an entry of `/XObject` names. A picture is none.
    fn block(&self, entry: Option<&Object>) -> Option<Stream> {
        let stream = match entry? {
            Object::Reference(id) => self.doc.get_object(*id).ok()?.as_stream().ok()?,
            Object::Stream(stream) => stream,
            _ => return None,
        };
        is_form(self.doc, stream).then(|| stream.clone())
    }

    /// A copy of `block` that starts with its place and draws its own blocks as copies too.
    fn copy(
        &mut self,
        block: &Stream,
        around: &Dictionary,
        current: Matrix,
        depth: usize,
    ) -> Result<ObjectId, Unplaced> {
        let own = match block.dict.get(b"Matrix") {
            Ok(entry) => resolved(self.doc, entry)
                .and_then(|m| m.as_array().ok())
                .and_then(|m| matrix(m))
                .ok_or(Unplaced::Unreadable)?,
            Err(_) => IDENTITY,
        };
        // A block without resources uses those of what draws it, as pdf-extract does.
        let resources = match block.dict.get(b"Resources") {
            Ok(entry) => dictionary(self.doc, Some(entry)),
            Err(_) => around.clone(),
        };
        let body = if block.dict.has(b"Filter") {
            block.decompressed_content()?
        } else {
            block.content.clone()
        };
        self.blocks += 1;
        let prefix = format!("TnBlock{}-", self.blocks);
        let (body, resources) =
            self.rewrite(&body, &resources, compose(own, current), &prefix, depth + 1)?;
        self.meter
            .charge(body.len().saturating_add(COPY_OVERHEAD))?;
        let mut dict = Dictionary::new();
        dict.set("Type", "XObject");
        dict.set("Subtype", "Form");
        dict.set("Resources", resources);
        let id = self.doc.add_object(Stream::new(dict, body));
        self.added.push(id);
        Ok(id)
    }
}

/// What a copy holds beside its content: its dictionary, and its entry in the document.
const COPY_OVERHEAD: usize = 2_048;

/// A font's name inside a block. The page's own fonts keep theirs.
fn renamed(prefix: &str, name: &[u8]) -> Vec<u8> {
    [prefix.as_bytes(), name].concat()
}

/// A number of a matrix. The format holds single precision, which is a thousandth of a point on
/// any page.
#[allow(clippy::cast_possible_truncation)]
fn real(number: f64) -> Object {
    Object::Real(number as f32)
}

/// Whether any object the page may draw is a block. Most pages draw pictures or nothing.
fn draws_blocks(doc: &Document, resources: &Dictionary) -> bool {
    dictionary(doc, resources.get(b"XObject").ok())
        .iter()
        .filter_map(|(_, entry)| resolved(doc, entry)?.as_stream().ok())
        .any(|stream| is_form(doc, stream))
}

fn is_form(doc: &Document, stream: &Stream) -> bool {
    stream
        .dict
        .get(b"Subtype")
        .ok()
        .and_then(|kind| resolved(doc, kind))
        .and_then(|kind| kind.as_name().ok())
        == Some(b"Form")
}

/// What a reference points at, or the object itself.
fn resolved<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Object> {
    match object {
        Object::Reference(id) => doc.get_object(*id).ok(),
        other => Some(other),
    }
}

/// A dictionary given in place or by reference; empty when there is none.
fn dictionary(doc: &Document, object: Option<&Object>) -> Dictionary {
    object
        .and_then(|object| resolved(doc, object))
        .and_then(|object| object.as_dict().ok())
        .cloned()
        .unwrap_or_default()
}

/// An entry of the page, or of the nearest page-tree node above it that has one.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = page;
    for _ in 0..MAX_PARENTS {
        let node = doc.get_dictionary(at).ok()?;
        if let Ok(found) = node.get(key) {
            return Some(found.clone());
        }
        at = node.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
