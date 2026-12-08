//! A ceiling on what a cache's values weigh together.

use std::fmt;

/// The most a cache's values may weigh together, and how to weigh one.
///
/// # Why a count was not enough
///
/// [`CachePolicy::max_entries`](crate::CachePolicy::max_entries) bounds how many values a
/// cache holds, not how much memory they take, and the values this family caches differ by
/// four orders of magnitude: a parsed spreadsheet can hold five million cells, a ministry
/// page is tens to a few hundred kilobytes of HTML. Sixty-four of the first is tens of gigabytes, and a count of
/// sixty-four allowed it (CODE-15). A budget weighs each value as it is stored and drops
/// the oldest until the total is back under it.
///
/// # One value heavier than the whole budget
///
/// Kept, alone: everything older goes, and the next value stored sends it too. Refusing to
/// cache it would make paging through a large table download and parse the whole file
/// again for every page, and the largest value is already bounded where it is made — the
/// parser's ingest limits for a table. So the ceiling is the larger of the budget and the
/// largest single value, and both are fixed numbers.
///
/// # Weights are estimates
///
/// A weigher counts what it can see — the heap a value's strings and vectors hold, plus
/// their inline sizes — and not the allocator's overhead. It is a bound to keep resident
/// memory in proportion, not an accounting of it.
pub struct ByteBudget<T> {
    max_bytes: usize,
    weigh: fn(&T) -> usize,
}

impl<T> ByteBudget<T> {
    /// At most `max_bytes` together, each value weighed by `weigh`.
    #[must_use]
    pub const fn new(max_bytes: usize, weigh: fn(&T) -> usize) -> Self {
        Self { max_bytes, weigh }
    }

    /// The ceiling.
    #[must_use]
    pub const fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// What `value` weighs.
    #[must_use]
    pub fn weigh(&self, value: &T) -> usize {
        (self.weigh)(value)
    }
}

impl<T> Clone for ByteBudget<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ByteBudget<T> {}

impl<T> fmt::Debug for ByteBudget<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ByteBudget")
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}
