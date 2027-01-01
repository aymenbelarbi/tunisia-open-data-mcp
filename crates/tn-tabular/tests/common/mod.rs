//! PDFs built in memory for the PDF tests, so every byte a test reads is visible in source.
//!
//! The repository held no PDF at all until these (CODE-20). Recording portal files would
//! pin whatever else those files contain; building them with lopdf, the library the reader
//! itself uses, keeps each fixture to the one property its test is about.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// A document under construction: pages share one resource dictionary.
pub(crate) struct Builder {
    pub(crate) doc: Document,
    pages_id: ObjectId,
    kids: Vec<Object>,
    pub(crate) fonts: Dictionary,
    pub(crate) xobjects: Dictionary,
}

impl Builder {
    pub(crate) fn new() -> Self {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        Self {
            doc,
            pages_id,
            kids: Vec::new(),
            fonts: Dictionary::new(),
            xobjects: Dictionary::new(),
        }
    }

    /// The standard Helvetica, in WinAnsi, which covers French.
    pub(crate) fn helvetica(&mut self, name: &str) {
        let id = self.doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        self.fonts.set(name, id);
    }

    /// A font whose encoding is a name pdf-extract does not know.
    ///
    /// pdf-extract answers that with `panic!("unexpected encoding")` (lib.rs:359 in 0.12.0,
    /// unchanged in 0.12.1): the 638-byte reproduction from the audit (CODE-02).
    pub(crate) fn bogus_encoding_font(&mut self, name: &str) {
        let id = self.doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "BogusEncoding",
        });
        self.fonts.set(name, id);
    }

    /// A composite font whose two-byte codes map to the characters of `text` through a
    /// ToUnicode CMap. Returns the hex string that draws `text` in it.
    pub(crate) fn unicode_font(&mut self, name: &str, text: &str) -> Vec<u8> {
        self.composite_font(name, text, dictionary! { "DW" => 500 })
    }

    /// [`Self::unicode_font`] with the glyph widths exactly as `widths` declares them: the
    /// `/DW` and `/W` entries of its descendant font. Codes count from 1, in the order of
    /// the characters' code points.
    pub(crate) fn composite_font(&mut self, name: &str, text: &str, widths: Dictionary) -> Vec<u8> {
        let mut chars: Vec<char> = text.chars().collect();
        chars.sort_unstable();
        chars.dedup();
        let code =
            |c: char| u16::try_from(chars.iter().position(|x| *x == c).unwrap() + 1).unwrap();
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        cmap.push_str(&format!("{} beginbfchar\n", chars.len()));
        for c in &chars {
            let sign = if *c == LAM_ALEF {
                "لا".to_owned()
            } else {
                c.to_string()
            };
            let encoded: String = sign.encode_utf16().map(|u| format!("{u:04X}")).collect();
            cmap.push_str(&format!("<{:04X}> <{encoded}>\n", code(*c)));
        }
        cmap.push_str(
            "endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
        );
        self.composite_with_map(name, cmap, widths);
        text.chars().flat_map(|c| code(c).to_be_bytes()).collect()
    }

    /// A composite font with exactly this `/ToUnicode` map and these glyph widths.
    pub(crate) fn composite_with_map(&mut self, name: &str, cmap: String, widths: Dictionary) {
        let to_unicode = self
            .doc
            .add_object(Stream::new(Dictionary::new(), cmap.into_bytes()));
        let descriptor = self.doc.add_object(dictionary! {
            "Type" => "FontDescriptor",
            "FontName" => "ArialUnicode",
            "Flags" => 32,
            "FontBBox" => vec![0.into(), 0.into(), 1000.into(), 1000.into()],
            "ItalicAngle" => 0,
            "Ascent" => 1000,
            "Descent" => 0,
            "CapHeight" => 700,
            "StemV" => 80,
        });
        let mut descendant = dictionary! {
            "Type" => "Font",
            "Subtype" => "CIDFontType2",
            "BaseFont" => "ArialUnicode",
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"),
                "Supplement" => 0,
            },
            "FontDescriptor" => descriptor,
        };
        for (key, value) in widths {
            descendant.set(key, value);
        }
        let descendant = self.doc.add_object(descendant);
        let font = self.doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type0",
            "BaseFont" => "ArialUnicode",
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![descendant.into()],
            "ToUnicode" => to_unicode,
        });
        self.fonts.set(name, font);
    }

    /// A composite font called `font`, whose map gives each of these codes its sign.
    pub(crate) fn named_font(&mut self, name: &str, font: &str, signs: &[(u16, &str)]) {
        let mut cmap = format!(
            "begincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{} beginbfchar\n",
            signs.len()
        );
        for (code, sign) in signs {
            let encoded: String = sign.encode_utf16().map(|u| format!("{u:04X}")).collect();
            cmap.push_str(&format!("<{code:04X}> <{encoded}>\n"));
        }
        cmap.push_str("endbfchar\nendcmap\n");
        self.composite_with_map(name, cmap, dictionary! { "DW" => 500 });
        let id = self
            .fonts
            .get(name.as_bytes())
            .and_then(Object::as_reference)
            .unwrap();
        self.doc
            .get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .unwrap()
            .set("BaseFont", font);
    }

    /// A copy of the font `of` that is called `font` and has the same map.
    pub(crate) fn same_map_as(&mut self, name: &str, of: &str, font: &str) {
        let id = self
            .fonts
            .get(of.as_bytes())
            .and_then(Object::as_reference)
            .unwrap();
        let mut copy = self
            .doc
            .get_object(id)
            .and_then(Object::as_dict)
            .unwrap()
            .clone();
        copy.set("BaseFont", font);
        let copy = self.doc.add_object(copy);
        self.fonts.set(name, copy);
    }

    /// Helvetica with a `/ToUnicode` map of exactly `cmap`, for the font-parser tests.
    pub(crate) fn font_with_to_unicode(&mut self, name: &str, cmap: Vec<u8>) {
        let to_unicode = self.doc.add_object(Stream::new(Dictionary::new(), cmap));
        let id = self.doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
            "ToUnicode" => to_unicode,
        });
        self.fonts.set(name, id);
    }

    /// A Type 1 font embedding `program` as its `/FontFile`, which pdf-extract parses for
    /// the font's built-in encoding.
    pub(crate) fn type1_font(&mut self, name: &str, program: Vec<u8>) {
        let file = self.doc.add_object(Stream::new(Dictionary::new(), program));
        let descriptor = self.doc.add_object(dictionary! {
            "Type" => "FontDescriptor",
            "FontName" => "Embedded",
            "Flags" => 32,
            "FontBBox" => vec![0.into(), 0.into(), 1000.into(), 1000.into()],
            "ItalicAngle" => 0,
            "Ascent" => 1000,
            "Descent" => 0,
            "CapHeight" => 700,
            "StemV" => 80,
            "FontFile" => file,
        });
        let id = self.doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Embedded",
            "FontDescriptor" => descriptor,
        });
        self.fonts.set(name, id);
    }

    /// The page tree's root, for a test that writes a page by hand.
    pub(crate) fn pages(&self) -> ObjectId {
        self.pages_id
    }

    /// A small grey image, drawable as `/Im1 Do`.
    pub(crate) fn image(&mut self, name: &str) {
        let mut image = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => 8,
                "Height" => 8,
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => 8,
            },
            vec![0x80; 64],
        );
        image.compress().unwrap();
        let id = self.doc.add_object(image);
        self.xobjects.set(name, id);
    }

    /// A form XObject at `id`, drawing `content`, with its own resources if given.
    pub(crate) fn form(&mut self, id: ObjectId, content: &[u8], resources: Option<Dictionary>) {
        let mut dict = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        };
        if let Some(resources) = resources {
            dict.set("Resources", resources);
        }
        self.doc
            .objects
            .insert(id, Object::Stream(Stream::new(dict, content.to_vec())));
    }

    /// Add a page whose dictionary is exactly `dict`; it is listed in the page tree.
    pub(crate) fn raw_page(&mut self, dict: Dictionary) {
        let page = self.doc.add_object(dict);
        self.kids.push(page.into());
    }

    /// Add a stream object and return its id.
    pub(crate) fn stream(&mut self, dict: Dictionary, content: Vec<u8>) -> ObjectId {
        self.doc.add_object(Stream::new(dict, content))
    }

    /// A page whose content is `operations`, Flate-compressed as producers write them.
    pub(crate) fn page(&mut self, operations: Vec<Operation>) {
        let mut stream = Stream::new(Dictionary::new(), Content { operations }.encode().unwrap());
        stream.compress().unwrap();
        let content = self.doc.add_object(stream);
        self.page_with_contents(Object::Reference(content));
    }

    /// A page with `/Contents` exactly as given.
    pub(crate) fn page_with_contents(&mut self, contents: Object) {
        let page = self.doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => self.pages_id,
            "Contents" => contents,
        });
        self.kids.push(page.into());
    }

    pub(crate) fn finish(mut self) -> Document {
        let resources = self.doc.add_object(dictionary! {
            "Font" => self.fonts.clone(),
            "XObject" => self.xobjects.clone(),
        });
        let count = i64::try_from(self.kids.len()).unwrap();
        self.doc.objects.insert(
            self.pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => self.kids.clone(),
                "Count" => count,
                "Resources" => resources,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            }),
        );
        let catalog = self.doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => self.pages_id,
        });
        self.doc.trailer.set("Root", catalog);
        self.doc
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        save(self.finish())
    }
}

pub(crate) fn save(mut doc: Document) -> Vec<u8> {
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

/// Draw `text` (bytes in the font's encoding) at the top of the page.
/// Stands, in a text given to [`Builder::composite_font`], for the one sign that is drawn for lam
/// and alef together, whose character map gives both letters.
pub(crate) const LAM_ALEF: char = '\u{E000}';

pub(crate) fn show(font: &str, text: Vec<u8>, hex: bool) -> Vec<Operation> {
    let string = if hex {
        Object::String(text, lopdf::StringFormat::Hexadecimal)
    } else {
        Object::string_literal(text)
    };
    vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![font.into(), 12.into()]),
        Operation::new("Td", vec![72.into(), 720.into()]),
        Operation::new("Tj", vec![string]),
        Operation::new("ET", vec![]),
    ]
}

/// Draw each piece at its own place, in the order given, at `size` points: what a producer
/// writes when it lays out a table cell by cell.
pub(crate) fn place(font: &str, size: i64, pieces: &[(i64, i64, Vec<u8>)]) -> Vec<Operation> {
    let mut operations = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec![font.into(), size.into()]),
    ];
    for (x, y, text) in pieces {
        operations.push(Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                (*x).into(),
                (*y).into(),
            ],
        ));
        operations.push(Operation::new(
            "Tj",
            vec![Object::String(
                text.clone(),
                lopdf::StringFormat::Hexadecimal,
            )],
        ));
    }
    operations.push(Operation::new("ET", vec![]));
    operations
}

/// French in the encoding Helvetica is declared with.
pub(crate) fn win_ansi(text: &str) -> Vec<u8> {
    let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(text);
    assert!(!unmappable, "{text} is not WinAnsi");
    bytes.into_owned()
}

/// A zlib stream that inflates to `mib` mebibytes of spaces, built without compressing them.
///
/// Compressing 300 MiB takes 19 seconds in a debug build. A deflate block that ends on a
/// sync flush is byte-aligned and refers only to itself, so one block holding a mebibyte
/// is compressed once and repeated: a valid stream of any size, built in milliseconds. The
/// checksum is the Adler-32 of `n` spaces in closed form.
pub(crate) fn zlib_spaces(mib: usize) -> Vec<u8> {
    let mut compress = flate2::Compress::new(flate2::Compression::best(), false);
    let one = vec![b' '; 1 << 20];
    let mut block = Vec::with_capacity(1 << 16);
    compress
        .compress_vec(&one, &mut block, flate2::FlushCompress::Sync)
        .unwrap();
    assert_eq!(
        compress.total_in(),
        1 << 20,
        "the block holds the whole mebibyte"
    );
    let mut out = vec![0x78, 0xDA];
    for _ in 0..mib {
        out.extend_from_slice(&block);
    }
    // A final, empty, fixed-Huffman block: BFINAL=1, BTYPE=01, end-of-block.
    out.extend_from_slice(&[0x03, 0x00]);
    out.extend_from_slice(&adler32_of_spaces(u128::try_from(mib).unwrap() << 20).to_be_bytes());
    out
}

fn adler32_of_spaces(n: u128) -> u32 {
    const MOD: u128 = 65_521;
    let a = (1 + 32 * n) % MOD;
    let b = (n + 32 * (n * (n + 1) / 2)) % MOD;
    u32::try_from((b << 16) | a).unwrap()
}

/// `/Filter /FlateDecode`, for a stream whose bytes are already compressed.
pub(crate) fn flate() -> Dictionary {
    dictionary! { "Filter" => "FlateDecode" }
}
