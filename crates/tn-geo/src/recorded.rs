//! The head of a recorded data file: where its rows come from.
//!
//! A file under `data/` begins with comment lines. Those of the form `# key   value` are facts
//! about the recording (a line that starts with more spaces carries the one above on), and an
//! answer states them, so a caller is told what the file itself says and not what somebody
//! remembered.

use std::borrow::Cow;

/// What a recorded file states about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The title the publisher gives the data.
    pub title: Cow<'static, str>,
    /// Who published it.
    pub publisher: Cow<'static, str>,
    /// The address it was read from.
    pub address: Cow<'static, str>,
    /// The edition or the date of the content, in the publisher's words where it has any.
    pub edition: Cow<'static, str>,
    /// The day it was read, `YYYY-MM-DD`.
    pub retrieved: Cow<'static, str>,
    /// The terms the publisher states, and where.
    pub terms: Cow<'static, str>,
    /// The SHA-256 of the publisher's file.
    pub sha256: Cow<'static, str>,
}

impl Recorded {
    /// The facts in the comment lines at the top of `text`, or the first key that is missing.
    ///
    /// # Errors
    ///
    /// The name of the key.
    pub fn read(text: &'static str) -> Result<Self, &'static str> {
        let value = |key: &'static str| -> Result<Cow<'static, str>, &'static str> {
            let mut lines = text.lines().map_while(|line| line.strip_prefix('#'));
            let first = lines
                .find_map(|line| {
                    let rest = line.strip_prefix(' ')?.strip_prefix(key)?;
                    rest.starts_with(' ').then(|| rest.trim())
                })
                .filter(|value| !value.is_empty())
                .ok_or(key)?;
            let more: Vec<&str> = lines
                .take_while(|line| line.starts_with("    "))
                .map(str::trim)
                .collect();
            Ok(if more.is_empty() {
                Cow::Borrowed(first)
            } else {
                Cow::Owned(format!("{first} {}", more.join(" ")))
            })
        };
        Ok(Self {
            title: value("title")?,
            publisher: value("publisher")?,
            address: value("address")?,
            edition: value("edition")?,
            retrieved: value("retrieved")?,
            terms: value("terms")?,
            sha256: value("sha256")?,
        })
    }
}

/// The rows of a recorded file: every line that is not a comment and not blank, with its number
/// counted from 1.
pub(crate) fn rows(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.starts_with('#') && !line.trim().is_empty())
        .map(|(n, line)| (n + 1, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_is_read_and_a_missing_key_is_named() {
        let head = "# Some words about the file.\n#\n# title      A\n# publisher  B\n\
                    # address    C\n# edition    D\n# retrieved  2027-01-01\n# terms      E, read\n\
                    #            on a day\n# sha256     f\n1\t# title  not this\n";
        let read = Recorded::read(head);
        assert_eq!(
            read.map(|r| (r.title, r.terms)),
            Ok(("A".into(), "E, read on a day".into()))
        );
        assert_eq!(Recorded::read("# title  A\n"), Err("publisher"));
        assert_eq!(
            rows(head).collect::<Vec<_>>(),
            [(11, "1\t# title  not this")]
        );
    }
}
