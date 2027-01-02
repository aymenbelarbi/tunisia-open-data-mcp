//! The bytes of a file that the caller has fetched so far.

/// Some bytes of a file: `length` of them from `first` on, counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// The first byte.
    pub first: u64,
    /// How many.
    pub length: u64,
}

impl Span {
    /// The byte after the last, if the file could be that long.
    fn end(self) -> Option<u64> {
        self.first.checked_add(self.length)
    }
}

/// An answer, or the bytes that are needed first.
#[derive(Debug, Clone, PartialEq)]
pub enum Step<T> {
    /// The answer.
    Ready(T),
    /// Fetch these bytes, add them to the [`Parts`] and ask again.
    Needs(Span),
}

/// The parts of a file held so far.
///
/// `B` is whatever the caller keeps bytes in, so that a block of four megabytes in a cache is
/// not copied to be looked at.
#[derive(Debug, Clone)]
pub struct Parts<B> {
    held: Vec<(u64, B)>,
    /// Where the file ends, once a part came back shorter than asked.
    end: Option<u64>,
}

impl<B> Default for Parts<B> {
    fn default() -> Self {
        Self {
            held: Vec::new(),
            end: None,
        }
    }
}

/// What is known of a span.
pub(crate) enum Lookup<'a> {
    Held(&'a [u8]),
    Missing,
    PastTheEnd,
}

impl<B: AsRef<[u8]>> Parts<B> {
    /// Keep what came back for `asked`. Fewer bytes than asked mean that the file ends there.
    pub fn add(&mut self, asked: Span, bytes: B) {
        let came = bytes.as_ref().len() as u64;
        if came < asked.length {
            self.end = Some(asked.first.saturating_add(came));
        }
        self.held.push((asked.first, bytes));
    }

    pub(crate) fn look_up(&self, span: Span) -> Lookup<'_> {
        let Some(end) = span.end() else {
            return Lookup::PastTheEnd;
        };
        let found = self.held.iter().find_map(|(first, bytes)| {
            let from = usize::try_from(span.first.checked_sub(*first)?).ok()?;
            let length = usize::try_from(span.length).ok()?;
            bytes.as_ref().get(from..from.checked_add(length)?)
        });
        match found {
            Some(bytes) => Lookup::Held(bytes),
            None if self.end.is_some_and(|file| end > file) => Lookup::PastTheEnd,
            None => Lookup::Missing,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic)]

    use super::*;

    const fn span(first: u64, length: u64) -> Span {
        Span { first, length }
    }

    fn held(parts: &Parts<Vec<u8>>, asked: Span) -> Option<&[u8]> {
        match parts.look_up(asked) {
            Lookup::Held(bytes) => Some(bytes),
            Lookup::Missing | Lookup::PastTheEnd => None,
        }
    }

    #[test]
    fn bytes_are_found_in_the_part_that_holds_them_all() {
        let mut parts = Parts::default();
        parts.add(span(0, 4), vec![0, 1, 2, 3]);
        parts.add(span(100, 3), vec![9, 8, 7]);
        assert_eq!(held(&parts, span(1, 2)), Some(&[1, 2][..]));
        assert_eq!(held(&parts, span(101, 2)), Some(&[8, 7][..]));
        // Partly held is not held.
        assert!(matches!(parts.look_up(span(2, 4)), Lookup::Missing));
        assert!(matches!(parts.look_up(span(50, 1)), Lookup::Missing));
    }

    #[test]
    fn a_part_that_came_back_short_marks_the_end_of_the_file() {
        let mut parts = Parts::default();
        parts.add(span(0, 10), vec![0; 6]);
        assert!(matches!(parts.look_up(span(4, 4)), Lookup::PastTheEnd));
        assert!(matches!(
            parts.look_up(span(u64::MAX, 4)),
            Lookup::PastTheEnd
        ));
        assert_eq!(held(&parts, span(4, 2)), Some(&[0, 0][..]));
    }
}
