//! `repeel` — count and strip *repeated* suffixes and prefixes.
//!
//! [`str::strip_suffix`] peels one layer and tells you whether it worked.
//! [`str::trim_end_matches`] peels *all* layers but never tells you how many
//! came off. This crate fills the gap between the two: it peels `n` layers
//! and reports how many it actually removed.
//!
//! | you need                          | std                | this crate |
//! |-----------------------------------|--------------------|------------|
//! | strip one, know if it worked      | `strip_suffix`     | —          |
//! | strip all, don't care how many    | `trim_end_matches` | —          |
//! | count how many are there          | —                  | [`PeelExt::trailing_repeats`] |
//! | strip up to *n*, get a receipt    | —                  | [`PeelExt::strip_trailing_repeats`] |
//! | strip exactly *n* or fail         | —                  | [`PeelExt::strip_suffix_n`] |
//! | peel both ends hand-over-hand, per-side receipt | — | [`PeelExt::strip_both_ends`] |
//! | peel both ends in lockstep (same k each side)   | — | [`PeelExt::strip_both_ends_symmetric`] |
//!
//! # Motivating example
//!
//! Splitting a run of trailing `!` into "text" and "was the run odd?" —
//! the code-review question this crate was extracted from:
//!
//! ```
//! use repeel::PeelExt;
//!
//! fn norm(text: &str) -> (&str, bool) {
//!     let n = text.trailing_repeats('!');
//!     let take = match n { 0 | 1 => n, 2 => 1, _ => 2 };
//!     (text.strip_trailing_repeats('!', take).0, matches!(n, 1 | 3..))
//! }
//!
//! assert_eq!(norm(".?;,!!!"), (".?;,!", true));
//! assert_eq!(norm(".?;,!!" ), (".?;,!", false));
//! assert_eq!(norm(".?;,!"), (".?;,", true));
//! ```
//!
//! # Stripping from both ends
//!
//! "Peel a pattern off both ends" sounds like one operation but is three,
//! and they disagree exactly when the two sides cannot peel equally. Take
//! `"!!!"` and strip `'!'` from both ends, as much as possible:
//!
//! ```
//! use repeel::{PeelExt, Sides};
//!
//! let s = "!!!";
//!
//! // hand-over-hand: one layer per side per round; the left end wins the
//! // final layer when the middle runs out.
//! assert_eq!(s.strip_both_ends('!', usize::MAX), ("", Sides::new(2, 1)));
//!
//! // strict lockstep: a round counts only if BOTH ends peel, otherwise it
//! // is rolled back — the middle `!` survives.
//! assert_eq!(s.strip_both_ends_symmetric('!', usize::MAX), ("!", 1));
//!
//! // the third answer is the order std's own `trim_matches` uses:
//! // saturate one end first, then the other. It keeps no counts, so
//! // compose the counted primitives when the counts matter:
//! let (after_left, l) = s.strip_leading_repeats('!', usize::MAX);
//! let (rest, r) = after_left.strip_trailing_repeats('!', usize::MAX);
//! assert_eq!(rest, "");
//! assert_eq!((l, r), (3, 0)); // the left end hogged everything
//! ```
//!
//! Pick by shape, not by taste:
//!
//! * The ends **must match** (quotes, brackets, "wrapped in `pat`") →
//!   [`PeelExt::strip_both_ends_symmetric`]. It refuses lopsided input
//!   outright (`k = 0`) instead of peeling an unbalanced half.
//! * You want to **eat as much as possible, fairly** (padding or frame
//!   markers on both edges) → [`PeelExt::strip_both_ends`]. Neither side
//!   hogs the middle until one genuinely runs dry.
//! * You genuinely want **one side to dominate** → compose
//!   [`PeelExt::strip_prefix_n`] and [`PeelExt::strip_suffix_n`]
//!   yourself, exactly as [`str::trim_matches`] does internally.
//!
//! # The `Sides` receipt
//!
//! [`PeelExt::strip_both_ends`] reports its work as a [`Sides`] value:
//! named fields instead of the 0.2.0 positional tuple, because a
//! `(rest, usize, usize)` triple is exactly how `left`/`right` counts get
//! silently swapped — every use site re-derives the meaning from position.
//! [`Sides`] carries the names to every use site instead.
//!
//! ```
//! use repeel::{PeelExt, Sides};
//!
//! let (rest, sides) = "!!!".strip_both_ends('!', usize::MAX);
//! assert_eq!(rest, "");
//! assert_eq!(sides, Sides { left: 2, right: 1 });
//!
//! // aggregate queries instead of field arithmetic:
//! assert_eq!(sides.total(), 3);
//! assert!(!sides.is_balanced()); // the odd layer made it lopsided
//!
//! // migrating from the 0.2.0 tuple? `Sides` round-trips through one:
//! let (l, r): (usize, usize) = sides.into();
//! assert_eq!((l, r), (2, 1));
//! ```
//!
//! `left` is always the **start** of the string and `right` always the
//! **end** — positional names, not typographical ones, so they stay
//! meaningful for right-to-left scripts. The lockstep
//! [`PeelExt::strip_both_ends_symmetric`] keeps its plain `k`: by
//! construction both sides peel equally, so a `Sides { k, k }` would add
//! nothing to disambiguate.
//!
//! # Semantics
//!
//! * One "repeat" is one more successful [`str::strip_suffix`] /
//!   [`str::strip_prefix`] call. Patterns are applied greedily from the edge
//!   and **may overlap themselves**:
//!   `"!!!".trailing_repeats("!!")` is `1`, because after the first strip
//!   only `"!"` remains.
//! * An **empty pattern matches infinitely often**, so it is defined to
//!   *never* count as a repeat. Every method treats it as a no-op:
//!
//!   ```
//!   use repeel::PeelExt;
//!
//!   assert_eq!("hi".trailing_repeats(""), 0);
//!   assert_eq!("hi".strip_trailing_repeats("", 10), ("hi", 0));
//!   assert_eq!("hi".strip_suffix_n("", 0), Some("hi"));
//!   assert_eq!("hi".strip_suffix_n("", 1), None);
//!   ```
//!
//! * All methods are total: no panics, no allocations, everything borrows
//!   (`&str` in, `&str` out).
//! * Both-ends methods cap each side independently via `max_each`; the
//!   tie-break is "left peels first", so on `"!!!"` the left end gets the
//!   final layer. Refusals are permanent — stripping only shortens the
//!   string, so once an end refuses, the other continues alone up to its
//!   own cap. The hand-over-hand receipt is a [`Sides`], not a positional
//!   tuple — the field names travel with the value instead of being
//!   re-derived from position.
//! * [`PeelExt::strip_both_ends_symmetric`] rolls back any round where the
//!   right end refuses after the left one peeled. That rollback *is* the
//!   lockstep guarantee, not a failure mode.
//!
//! # Patterns
//!
//! Methods accept any [`Pat`]: a `char` (`'!'`) or a `&str` (`"‽‽"`).
//! Multibyte patterns are fully supported — no manual byte slicing needed.
//! The trait is sealed, so these two remain the only options.
//!
//! # `no_std`
//!
//! The crate is `#![no_std]` with zero dependencies; everything lives in
//! `core`.
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod sealed {
    pub trait Sealed {}
    impl Sealed for char {}
    impl Sealed for &str {}
    impl Sealed for str {}
}

/// An exact-match pattern accepted by the [`PeelExt`] methods.
///
/// Implemented for `char` and `&str` only. The trait is **sealed** so that
/// downstream crates cannot add impls; adding new impls here is therefore a
/// non-breaking change.
pub trait Pat: sealed::Sealed {
    /// Byte length of the pattern. Empty patterns never count as repeats.
    #[doc(hidden)]
    fn pat_len(&self) -> usize;
    /// One `str::strip_suffix` step.
    #[doc(hidden)]
    fn cut_suffix<'a>(&self, s: &'a str) -> Option<&'a str>;
    /// One `str::strip_prefix` step.
    #[doc(hidden)]
    fn cut_prefix<'a>(&self, s: &'a str) -> Option<&'a str>;
}

impl Pat for char {
    fn pat_len(&self) -> usize {
        self.len_utf8()
    }
    fn cut_suffix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_suffix(*self)
    }
    fn cut_prefix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_prefix(*self)
    }
}

impl<'p> Pat for &'p str {
    fn pat_len(&self) -> usize {
        self.len()
    }
    fn cut_suffix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_suffix(*self)
    }
    fn cut_prefix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_prefix(*self)
    }
}

/// Per-side strip counts reported by [`PeelExt::strip_both_ends`].
///
/// `left` counts layers peeled from the **start** of the string, `right`
/// from the **end**. The names are positional, not typographical: they
/// remain meaningful for right-to-left scripts. Prefer the aggregate
/// helpers ([`Sides::total`], [`Sides::is_balanced`]) over field
/// arithmetic when the individual values are not needed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use = "the per-side counts are the point of this receipt"]
pub struct Sides {
    /// Layers peeled from the start of the string.
    pub left: usize,
    /// Layers peeled from the end of the string.
    pub right: usize,
}

impl Sides {
    /// A receipt for `left` start-strips and `right` end-strips.
    #[inline]
    #[must_use]
    pub const fn new(left: usize, right: usize) -> Self {
        Self { left, right }
    }

    /// Total layers peeled, `left + right`.
    ///
    /// Together with the pattern length this is what byte conservation
    /// looks like:
    /// `original.len() == rest.len() + sides.total() * pat.len()`.
    #[inline]
    #[must_use]
    pub const fn total(self) -> usize {
        self.left + self.right
    }

    /// `true` if both ends peeled the same number of layers.
    ///
    /// Vacuously `true` when nothing was peeled. On a balanced greedy
    /// [`PeelExt::strip_both_ends`] run, the lockstep
    /// [`PeelExt::strip_both_ends_symmetric`] would peel the same `k`
    /// per side.
    #[inline]
    #[must_use]
    pub const fn is_balanced(self) -> bool {
        self.left == self.right
    }
}

impl From<(usize, usize)> for Sides {
    fn from((left, right): (usize, usize)) -> Self {
        Self { left, right }
    }
}

impl From<Sides> for (usize, usize) {
    fn from(s: Sides) -> Self {
        (s.left, s.right)
    }
}

/// Counted, repeated suffix/prefix stripping for [`str`].
///
/// See the [crate docs](crate) for the exact semantics: overlapping
/// patterns, empty patterns, and the guarantee that nothing here panics.
pub trait PeelExt: sealed::Sealed {
    /// Counts how many times `pat` occurs in a row at the **end** of `self`,
    /// i.e. how many consecutive [`str::strip_suffix`] calls would succeed.
    ///
    /// To peel everything and learn how many layers came off in one call,
    /// use [`PeelExt::strip_trailing_repeats`] with `usize::MAX`.
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!("!!!".trailing_repeats('!'), 3);
    /// assert_eq!(".?;,!".trailing_repeats('!'), 1);
    /// assert_eq!(".?;,".trailing_repeats('!'), 0);
    ///
    /// // patterns may overlap themselves; "repeat" = "one more strip":
    /// assert_eq!("!!!".trailing_repeats("!!"), 1);
    /// assert_eq!("!!!!".trailing_repeats("!!"), 2);
    ///
    /// // multibyte patterns are fine — no byte slicing required:
    /// assert_eq!(".?;‽‽‽".trailing_repeats('‽'), 3);
    /// ```
    #[must_use]
    fn trailing_repeats<P: Pat>(&self, pat: P) -> usize;

    /// Peels `pat` off the **end** of `self` at most `max` times and returns
    /// the remaining string together with the number of strips actually
    /// performed (`0 <= removed <= max`). Pass `usize::MAX` to strip every
    /// repetition.
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!(".?;,!!!".strip_trailing_repeats('!', 2), (".?;,!", 2));
    /// assert_eq!(".?;,!!!".strip_trailing_repeats('!', 5), (".?;,", 3));
    /// assert_eq!(".?;,!!!".strip_trailing_repeats('!', usize::MAX), (".?;,", 3));
    /// assert_eq!(".?;,".strip_trailing_repeats('!', 3), (".?;,", 0));
    /// assert_eq!(".?;,!!".strip_trailing_repeats('!', 0), (".?;,!!", 0));
    /// ```
    fn strip_trailing_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize);

    /// Peels `pat` off the **end** of `self` exactly `n` times; [`None`] if
    /// `self` has fewer than `n` repetitions. `n == 0` is the identity.
    ///
    /// This is the named form of the `let ... else` strip ladder:
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!(".?;,!!!".strip_suffix_n('!', 3), Some(".?;,"));
    /// assert_eq!(".?;,!!".strip_suffix_n('!', 3), None);
    /// assert_eq!(".?;,".strip_suffix_n('!', 0), Some(".?;,"));
    /// ```
    fn strip_suffix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str>;

    /// Counts how many times `pat` occurs in a row at the **start** of
    /// `self`; the mirror image of [`PeelExt::trailing_repeats`].
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!("!!!abc".leading_repeats('!'), 3);
    /// assert_eq!("!abc".leading_repeats('!'), 1);
    /// assert_eq!("abc".leading_repeats('!'), 0);
    /// ```
    #[must_use]
    fn leading_repeats<P: Pat>(&self, pat: P) -> usize;

    /// Peels `pat` off the **start** of `self` at most `max` times and
    /// returns `(rest, removed)`; the mirror image of
    /// [`PeelExt::strip_trailing_repeats`].
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!("!!!abc".strip_leading_repeats('!', 2), ("!abc", 2));
    /// assert_eq!("!!!abc".strip_leading_repeats('!', usize::MAX), ("abc", 3));
    /// assert_eq!("abc".strip_leading_repeats('!', 2), ("abc", 0));
    /// ```
    fn strip_leading_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize);

    /// Peels `pat` off the **start** of `self` exactly `n` times; [`None`]
    /// if `self` has fewer than `n` repetitions. `n == 0` is the identity.
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// assert_eq!("!!!abc".strip_prefix_n('!', 3), Some("abc"));
    /// assert_eq!("!!abc".strip_prefix_n('!', 3), None);
    /// ```
    fn strip_prefix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str>;

    /// Peels `pat` off **both ends** of `self`, hand-over-hand: each round
    /// takes one layer from the left end, then one from the right end, and
    /// stops when an end refuses or either side has reached `max_each`.
    ///
    /// Returns the remaining string and a [`Sides`] receipt counting the
    /// strips performed on each end. See
    /// [Stripping from both ends](crate#stripping-from-both-ends) for the
    /// three-way comparison against
    /// [`PeelExt::strip_both_ends_symmetric`], and
    /// [The Sides receipt](crate#the-sides-receipt) for what `Sides`
    /// offers beyond its fields.
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::{PeelExt, Sides};
    ///
    /// // five layers split hand-over-hand: left wins the odd one
    /// assert_eq!("!!!!!".strip_both_ends('!', usize::MAX), ("", Sides::new(3, 2)));
    ///
    /// // a refusing end lets the other keep going alone
    /// assert_eq!("!xx!!!".strip_both_ends('!', usize::MAX), ("xx", Sides::new(1, 3)));
    ///
    /// // caps are per-side
    /// assert_eq!("!!!!!".strip_both_ends('!', 2), ("!", Sides::new(2, 2)));
    /// ```
    fn strip_both_ends<P: Pat>(&self, pat: P, max_each: usize) -> (&str, Sides);

    /// Peels the **same number** of layers from each end: a round counts
    /// only if *both* ends succeed, otherwise the whole round is rolled
    /// back. Returns `(rest, k)` — `k` layers removed from *each* side
    /// (`2 * k` in total), `rest` the untouched middle.
    ///
    /// Deliberately strict: on `"!!!"` it removes one layer per side and
    /// leaves the middle `!` alone, because two layers per side would need
    /// four `!` and the string only has three.
    ///
    /// # Examples
    ///
    /// ```
    /// use repeel::PeelExt;
    ///
    /// // unwrapping a quoted string — `k` is layers per side
    /// assert_eq!("''hi''".strip_both_ends_symmetric('\'', usize::MAX), ("hi", 2));
    ///
    /// // strict about odd middles
    /// assert_eq!("!!!".strip_both_ends_symmetric('!', usize::MAX), ("!", 1));
    /// assert_eq!("!!!!".strip_both_ends_symmetric('!', usize::MAX), ("", 2));
    ///
    /// // an unbalanced wrapper is refused entirely (k = 0)
    /// assert_eq!("!hi".strip_both_ends_symmetric('!', usize::MAX), ("!hi", 0));
    /// ```
    fn strip_both_ends_symmetric<P: Pat>(&self, pat: P, max_each: usize) -> (&str, usize);
}

impl PeelExt for str {
    fn trailing_repeats<P: Pat>(&self, pat: P) -> usize {
        if pat.pat_len() == 0 {
            return 0; // an empty pattern would match forever
        }
        let mut rest = self;
        let mut n = 0;
        while let Some(stripped) = pat.cut_suffix(rest) {
            rest = stripped;
            n += 1;
        }
        n
    }

    fn strip_trailing_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize) {
        if pat.pat_len() == 0 {
            return (self, 0);
        }
        let mut rest = self;
        let mut removed = 0;
        while removed < max {
            match pat.cut_suffix(rest) {
                Some(stripped) => {
                    rest = stripped;
                    removed += 1;
                }
                None => break,
            }
        }
        (rest, removed)
    }

    fn strip_suffix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str> {
        if pat.pat_len() == 0 {
            // empty patterns never count as a repeat
            return if n == 0 { Some(self) } else { None };
        }
        let mut rest = self;
        for _ in 0..n {
            rest = match pat.cut_suffix(rest) {
                Some(stripped) => stripped,
                None => return None,
            };
        }
        Some(rest)
    }

    fn leading_repeats<P: Pat>(&self, pat: P) -> usize {
        if pat.pat_len() == 0 {
            return 0;
        }
        let mut rest = self;
        let mut n = 0;
        while let Some(stripped) = pat.cut_prefix(rest) {
            rest = stripped;
            n += 1;
        }
        n
    }

    fn strip_leading_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize) {
        if pat.pat_len() == 0 {
            return (self, 0);
        }
        let mut rest = self;
        let mut removed = 0;
        while removed < max {
            match pat.cut_prefix(rest) {
                Some(stripped) => {
                    rest = stripped;
                    removed += 1;
                }
                None => break,
            }
        }
        (rest, removed)
    }

    fn strip_prefix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str> {
        if pat.pat_len() == 0 {
            return if n == 0 { Some(self) } else { None };
        }
        let mut rest = self;
        for _ in 0..n {
            rest = match pat.cut_prefix(rest) {
                Some(stripped) => stripped,
                None => return None,
            };
        }
        Some(rest)
    }

    fn strip_both_ends<P: Pat>(&self, pat: P, max_each: usize) -> (&str, Sides) {
        if pat.pat_len() == 0 {
            return (self, Sides::default()); // an empty pattern would match forever
        }
        let (mut rest, mut left, mut right) = (self, 0, 0);
        loop {
            let mut progressed = false;
            if left < max_each {
                if let Some(next) = pat.cut_prefix(rest) {
                    rest = next;
                    left += 1;
                    progressed = true;
                }
            }
            if right < max_each {
                if let Some(next) = pat.cut_suffix(rest) {
                    rest = next;
                    right += 1;
                    progressed = true;
                }
            }
            if !progressed || (left >= max_each && right >= max_each) {
                break;
            }
        }
        (rest, Sides::new(left, right))
    }

    fn strip_both_ends_symmetric<P: Pat>(&self, pat: P, max_each: usize) -> (&str, usize) {
        if pat.pat_len() == 0 {
            return (self, 0);
        }
        let mut rest = self;
        let mut k = 0;
        while k < max_each {
            // a round counts only if BOTH ends peel; `and_then` rolls the
            // round back when the right end refuses after the left ate
            match pat.cut_prefix(rest).and_then(|mid| pat.cut_suffix(mid)) {
                Some(next) => {
                    rest = next;
                    k += 1;
                }
                None => break,
            }
        }
        (rest, k)
    }
}

#[cfg(test)]
mod tests {
    use super::{PeelExt, Sides};

    #[test]
    fn counts_trailing_repeats() {
        assert_eq!("!!!".trailing_repeats('!'), 3);
        assert_eq!("ab!!".trailing_repeats("!!"), 1);
        assert_eq!("ab!".trailing_repeats("!!"), 0);
        assert_eq!("".trailing_repeats('!'), 0);
        assert_eq!("!".trailing_repeats("!!!"), 0);
    }

    #[test]
    fn counts_leading_repeats() {
        assert_eq!("!!!ab".leading_repeats('!'), 3);
        assert_eq!("¡!ab".leading_repeats('!'), 0);
        assert_eq!("".leading_repeats('!'), 0);
    }

    #[test]
    fn empty_pattern_never_repeats() {
        for s in ["", "!", "hi"] {
            assert_eq!(s.trailing_repeats(""), 0);
            assert_eq!(s.leading_repeats(""), 0);
            assert_eq!(s.strip_trailing_repeats("", 5), (s, 0));
            assert_eq!(s.strip_leading_repeats("", 5), (s, 0));
            assert_eq!(s.strip_suffix_n("", 0), Some(s));
            assert_eq!(s.strip_prefix_n("", 0), Some(s));
            assert_eq!(s.strip_suffix_n("", 1), None);
            assert_eq!(s.strip_prefix_n("", 1), None);
        }
    }

    #[test]
    fn strips_up_to_max() {
        assert_eq!(".?;,!!!".strip_trailing_repeats('!', 2), (".?;,!", 2));
        assert_eq!(".?;,!!!".strip_trailing_repeats('!', usize::MAX), (".?;,", 3));
        assert_eq!(".?;,".strip_trailing_repeats('!', 3), (".?;,", 0));
        assert_eq!("!!!ab".strip_leading_repeats('!', 2), ("!ab", 2));
        assert_eq!("!!!ab".strip_leading_repeats('!', usize::MAX), ("ab", 3));
    }

    #[test]
    fn strips_exactly_n() {
        assert_eq!(".?;,!!!".strip_suffix_n('!', 3), Some(".?;,"));
        assert_eq!(".?;,!!".strip_suffix_n('!', 3), None);
        assert_eq!(".?;,!!".strip_suffix_n('!', 0), Some(".?;,!!"));
        assert_eq!("!!!ab".strip_prefix_n('!', 3), Some("ab"));
        assert_eq!("!!ab".strip_prefix_n('!', 3), None);
        assert_eq!("!!ab".strip_prefix_n('!', 2), Some("ab"));
        assert_eq!(".?,!!".strip_suffix_n('!', 2), Some(".?,"));
        // n beyond the repeat count must still fail, not stop short
        assert_eq!(".?,!!!".strip_suffix_n('!', 4), None);
        assert_eq!("!!!ab".strip_prefix_n('!', 4), None);
    }

    #[test]
    fn multibyte_patterns() {
        assert_eq!(".?;‽‽‽".trailing_repeats('‽'), 3);
        assert_eq!(".?;‽‽‽".trailing_repeats("‽"), 3);
        assert_eq!(".?;‽‽‽".strip_suffix_n("‽‽", 1), Some(".?;‽"));
        assert_eq!("‽‽‽".strip_trailing_repeats("‽", usize::MAX), ("", 3));
        assert_eq!("¡‽‽".leading_repeats('‽'), 0);
    }

    #[test]
    fn char_and_str_patterns_agree() {
        for s in ["", "!", "!!", "a!", "a!!", "a!!!", "‽‽"] {
            assert_eq!(s.trailing_repeats('!'), s.trailing_repeats("!"));
            assert_eq!(s.leading_repeats('!'), s.leading_repeats("!"));
        }
    }

    /// The motivating function from the code-review thread that spawned
    /// this crate, rewritten on top of `repeel`.
    fn norm(text: &str) -> (&str, bool) {
        let n = text.trailing_repeats('!');
        let take = match n { 0 | 1 => n, 2 => 1, _ => 2 };
        (text.strip_trailing_repeats('!', take).0, matches!(n, 1 | 3..))
    }

    /// sigseis' sequential strip ladder, used verbatim as the reference
    /// oracle (the third rung rewritten as one more strip, as discussed).
    fn norm_ladder(orig: &str) -> (&str, bool) {
        let Some(first) = orig.strip_suffix('!') else { return (orig, false) };
        let Some(second) = first.strip_suffix('!') else { return (first, true) };
        let Some(third) = second.strip_suffix('!') else { return (first, false) };
        let _ = third;
        (second, true)
    }

    #[test]
    fn norm_agrees_with_the_ladder() {
        for text in [
            "", "!", "!!", "!!!", "!!!!", ".?;,!", ".?;,!!", ".?;,!!!", "a!b", "!a!", "‽!",
        ] {
            assert_eq!(norm(text), norm_ladder(text), "input: {text:?}");
        }
    }

    #[test]
    fn norm_agrees_on_every_short_string() {
        fn enumerate(prefix: String, depth: usize, out: &mut Vec<String>) {
            out.push(prefix.clone());
            if depth == 0 {
                return;
            }
            for c in ['.', '!'] {
                let mut next = prefix.clone();
                next.push(c);
                enumerate(next, depth - 1, out);
            }
        }
        let mut cases = Vec::new();
        enumerate(String::new(), 10, &mut cases); // 2047 strings over {'.', '!'}
        for text in &cases {
            assert_eq!(norm(text), norm_ladder(text), "input: {text:?}");
        }
    }

    #[test]
    fn examples_from_the_original_post() {
        assert_eq!(norm(".?;,!!!"), (".?;,!", true));
        assert_eq!(norm(".?;,!!"), (".?;,!", false));
        assert_eq!(norm(".?;,!"), (".?;,", true));
    }
    #[test]
    fn both_ends_hand_over_hand() {
        assert_eq!("!!!!!".strip_both_ends('!', usize::MAX), ("", Sides::new(3, 2)));
        assert_eq!("!!!!".strip_both_ends('!', usize::MAX), ("", Sides::new(2, 2)));
        assert_eq!("!!!".strip_both_ends('!', usize::MAX), ("", Sides::new(2, 1)));
        assert_eq!("!".strip_both_ends('!', usize::MAX), ("", Sides::new(1, 0)));
        assert_eq!("".strip_both_ends('!', usize::MAX), ("", Sides::new(0, 0)));
        // caps are per-side
        assert_eq!("!!!!!".strip_both_ends('!', 2), ("!", Sides::new(2, 2)));
        assert_eq!("!!!x!".strip_both_ends('!', 2), ("!x", Sides::new(2, 1)));
        assert_eq!("!!!x!".strip_both_ends('!', 1), ("!!x", Sides::new(1, 1)));
        // refusals are permanent; the other end keeps going alone
        assert_eq!("!xx!!!".strip_both_ends('!', usize::MAX), ("xx", Sides::new(1, 3)));
    }

    #[test]
    fn sides_receipt() {
        let (rest, sides) = "!!!".strip_both_ends('!', usize::MAX);
        assert_eq!(rest, "");
        assert_eq!(sides.left, 2);
        assert_eq!(sides.right, 1);
        assert_eq!(sides.total(), 3);
        assert!(!sides.is_balanced());
        // vacuously balanced when nothing — or symmetrically everything — peels
        assert!("".strip_both_ends('!', usize::MAX).1.is_balanced());
        assert!("!!!!".strip_both_ends('!', usize::MAX).1.is_balanced());
        // Default, Copy, and the 0.2.0 tuple migration path
        assert_eq!(Sides::default(), Sides::new(0, 0));
        let sides: Sides = (2, 1).into();
        let copy = sides; // Copy: receipts are cheap pass-around values
        let (l, r): (usize, usize) = sides.into();
        assert_eq!((l, r), (2, 1));
        assert_eq!(copy, sides);
    }

    #[test]
    fn both_ends_symmetric_lockstep() {
        assert_eq!("''hi''".strip_both_ends_symmetric('\'', usize::MAX), ("hi", 2));
        assert_eq!("!!!!".strip_both_ends_symmetric('!', usize::MAX), ("", 2));
        assert_eq!("!!!".strip_both_ends_symmetric('!', usize::MAX), ("!", 1));
        assert_eq!("!!!!!".strip_both_ends_symmetric('!', 2), ("!", 2));
        assert_eq!("!hi".strip_both_ends_symmetric('!', usize::MAX), ("!hi", 0));
        assert_eq!("!hi!!".strip_both_ends_symmetric('!', usize::MAX), ("hi!", 1));
        assert_eq!("".strip_both_ends_symmetric('!', 5), ("", 0));
    }

    #[test]
    fn both_ends_edge_cases() {
        // max_each = 0 is the identity
        assert_eq!("!!!".strip_both_ends('!', 0), ("!!!", Sides::new(0, 0)));
        assert_eq!("!!!".strip_both_ends_symmetric('!', 0), ("!!!", 0));
        // an empty pattern never repeats (same rule as 0.1.0)
        for s in ["", "!", "hi"] {
            assert_eq!(s.strip_both_ends("", 5), (s, Sides::new(0, 0)));
            assert_eq!(s.strip_both_ends_symmetric("", 5), (s, 0));
        }
    }

    #[test]
    fn both_ends_multibyte() {
        assert_eq!("‽x‽".strip_both_ends('‽', usize::MAX), ("x", Sides::new(1, 1)));
        assert_eq!("‽‽".strip_both_ends('‽', usize::MAX), ("", Sides::new(1, 1)));
        assert_eq!("‽".strip_both_ends('‽', usize::MAX), ("", Sides::new(1, 0)));
        // the classic divergence, multibyte edition: lockstep refuses,
        // hand-over-hand eats it from the left
        assert_eq!("‽".strip_both_ends_symmetric('‽', usize::MAX), ("‽", 0));
        assert_eq!("‽‽‽".strip_both_ends_symmetric('‽', usize::MAX), ("‽", 1));
    }

    #[test]
    fn both_ends_invariants() {
        let mut cases = Vec::new();
        for l in 0..=4 {
            for r in 0..=4 {
                for mid in ["", "x", "xx", "!x", "x!"] {
                    let mut s = String::new();
                    s.extend(core::iter::repeat('!').take(l));
                    s.push_str(mid);
                    s.extend(core::iter::repeat('!').take(r));
                    cases.push(s);
                }
            }
        }
        for s in &cases {
            let orig = s.len();
            let (rest, sides) = s.strip_both_ends('!', usize::MAX);
            assert_eq!(orig, rest.len() + sides.total() * '!'.len_utf8(), "{s:?}");
            let (rest2, k) = s.strip_both_ends_symmetric('!', usize::MAX);
            assert_eq!(orig, rest2.len() + 2 * k * '!'.len_utf8(), "{s:?}");
            // lockstep can never out-peel the greedy end on either side
            let (_, g) = s.strip_both_ends('!', usize::MAX);
            assert!(k <= g.left.min(g.right), "{s:?}");
        }
    }
}
