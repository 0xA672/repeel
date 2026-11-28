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
//! One-byte patterns take a word-at-a-time scan instead of one
//! `strip_suffix` call per layer; both-ends receipts are solved in
//! closed form over those two runs. Long patterns keep the one-peel-per
//! call ladder, which is asymptotically optimal for them.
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
//!
//! # Performance
//!
//! A one-byte pattern (any [`char`] outside the multibyte ranges, and any
//! one-byte `&str`) is peeled by scanning raw bytes a machine word at a
//! time instead of calling [`str::strip_suffix`] once per layer, and the
//! both-ends methods solve for the receipt in closed form instead of
//! looping. Longer patterns take one [`str::strip_suffix`] /
//! [`str::strip_prefix`] per layer, which is asymptotically optimal — every
//! byte a peel claims as a match has to be read. Both routes are
//! differentially tested against each other, so the byte paths are an
//! implementation detail, never an observable difference.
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
    /// The pattern as a single ASCII byte, if it is exactly one byte long.
    ///
    /// Such a pattern can be peeled by scanning raw bytes instead of calling
    /// [`Pat::cut_suffix`] / [`Pat::cut_prefix`] once per layer. Every
    /// one-byte UTF-8 sequence is ASCII, and an ASCII byte never occurs
    /// inside a multi-byte sequence, so every position adjacent to a run of
    /// this byte is a `char` boundary.
    #[doc(hidden)]
    fn single_byte(&self) -> Option<u8>;
}

impl Pat for char {
    #[inline]
    fn pat_len(&self) -> usize {
        self.len_utf8()
    }
    #[inline]
    fn cut_suffix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_suffix(*self)
    }
    #[inline]
    fn cut_prefix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_prefix(*self)
    }
    #[inline]
    fn single_byte(&self) -> Option<u8> {
        if self.len_utf8() == 1 {
            Some(*self as u8)
        } else {
            None
        }
    }
}

impl Pat for &str {
    #[inline]
    fn pat_len(&self) -> usize {
        self.len()
    }
    #[inline]
    fn cut_suffix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_suffix(*self)
    }
    #[inline]
    fn cut_prefix<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.strip_prefix(*self)
    }
    #[inline]
    fn single_byte(&self) -> Option<u8> {
        if self.len() == 1 {
            Some(self.as_bytes()[0])
        } else {
            None
        }
    }
}

/// Byte-oriented scanning primitives for single-byte patterns.
///
/// Only reached when [`Pat::single_byte`] returned [`Some`], which means the
/// pattern is one ASCII byte and therefore a whole `char` at every position
/// it occurs. [`same_word`] compares a machine word against the byte
/// broadcast across a whole word, so a run is counted eight bytes (on a
/// 64-bit target) per compare, with a scalar tail for the boundary word.
mod scan {
    use core::mem::size_of;

    const WORD: usize = size_of::<usize>();

    /// `true` if every byte of `chunk` equals `b`.
    #[inline]
    fn all_bytes_eq(chunk: &[u8], b: u8) -> bool {
        let mut word = [0u8; WORD];
        word.copy_from_slice(chunk);
        usize::from_ne_bytes(word) == usize::from_ne_bytes([b; WORD])
    }

    /// Number of trailing bytes equal to `b`.
    #[inline]
    pub fn trailing_run(bytes: &[u8], b: u8) -> usize {
        let mut n = 0;
        let mut chunks = bytes.rchunks_exact(WORD);
        for chunk in &mut chunks {
            if !all_bytes_eq(chunk, b) {
                // the last non-`b` byte is inside this word: finish scalar
                return n + chunk.iter().rev().take_while(|&&c| c == b).count();
            }
            n += WORD;
        }
        n + chunks.remainder().iter().rev().take_while(|&&c| c == b).count()
    }

    /// Number of leading bytes equal to `b`.
    #[inline]
    pub fn leading_run(bytes: &[u8], b: u8) -> usize {
        let mut n = 0;
        let mut chunks = bytes.chunks_exact(WORD);
        for chunk in &mut chunks {
            if !all_bytes_eq(chunk, b) {
                return n + chunk.iter().take_while(|&&c| c == b).count();
            }
            n += WORD;
        }
        n + chunks.remainder().iter().take_while(|&&c| c == b).count()
    }
}

/// The reference implementations: one peel per [`Pat::cut_suffix`] /
/// [`Pat::cut_prefix`] call.
///
/// Production code takes these paths whenever the pattern is longer than one
/// byte (or is a one-byte `&str`, which the byte paths also handle). They are
/// kept as free functions so the tests can run them side by side with the
/// byte paths on the same inputs — see `fast_paths_agree_with_the_ladder`.
mod general {
    use super::{Pat, Sides};

    /// Empty patterns never count as a repeat, so this is usually a no-op.
    #[inline]
    fn is_empty<P: Pat>(pat: &P) -> bool {
        pat.pat_len() == 0
    }

    #[inline]
    pub fn trailing_repeats<P: Pat>(s: &str, pat: P) -> usize {
        if is_empty(&pat) {
            return 0;
        }
        let mut rest = s;
        let mut n = 0;
        while let Some(stripped) = pat.cut_suffix(rest) {
            rest = stripped;
            n += 1;
        }
        n
    }

    #[inline]
    pub fn strip_trailing_repeats<P: Pat>(s: &str, pat: P, max: usize) -> (&str, usize) {
        if is_empty(&pat) {
            return (s, 0);
        }
        let mut rest = s;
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

    #[inline]
    pub fn strip_suffix_n<P: Pat>(s: &str, pat: P, n: usize) -> Option<&str> {
        if is_empty(&pat) {
            return if n == 0 { Some(s) } else { None };
        }
        let mut rest = s;
        for _ in 0..n {
            rest = pat.cut_suffix(rest)?;
        }
        Some(rest)
    }

    #[inline]
    pub fn leading_repeats<P: Pat>(s: &str, pat: P) -> usize {
        if is_empty(&pat) {
            return 0;
        }
        let mut rest = s;
        let mut n = 0;
        while let Some(stripped) = pat.cut_prefix(rest) {
            rest = stripped;
            n += 1;
        }
        n
    }

    #[inline]
    pub fn strip_leading_repeats<P: Pat>(s: &str, pat: P, max: usize) -> (&str, usize) {
        if is_empty(&pat) {
            return (s, 0);
        }
        let mut rest = s;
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

    #[inline]
    pub fn strip_prefix_n<P: Pat>(s: &str, pat: P, n: usize) -> Option<&str> {
        if is_empty(&pat) {
            return if n == 0 { Some(s) } else { None };
        }
        let mut rest = s;
        for _ in 0..n {
            rest = pat.cut_prefix(rest)?;
        }
        Some(rest)
    }

    #[inline]
    pub fn strip_both_ends<P: Pat>(s: &str, pat: P, max_each: usize) -> (&str, Sides) {
        if is_empty(&pat) {
            return (s, Sides::default());
        }
        let (mut rest, mut left, mut right) = (s, 0, 0);
        // A refusal is permanent: stripping only shortens the string, so an
        // end that failed once can never succeed later. Remember it instead
        // of re-attempting the cut every round.
        let (mut left_done, mut right_done) = (false, false);
        loop {
            let mut progressed = false;
            if !left_done && left < max_each {
                match pat.cut_prefix(rest) {
                    Some(next) => {
                        rest = next;
                        left += 1;
                        progressed = true;
                    }
                    None => left_done = true,
                }
            }
            if !right_done && right < max_each {
                match pat.cut_suffix(rest) {
                    Some(next) => {
                        rest = next;
                        right += 1;
                        progressed = true;
                    }
                    None => right_done = true,
                }
            }
            if !progressed || (left >= max_each && right >= max_each) {
                break;
            }
        }
        (rest, Sides::new(left, right))
    }

    #[inline]
    pub fn strip_both_ends_symmetric<P: Pat>(s: &str, pat: P, max_each: usize) -> (&str, usize) {
        if is_empty(&pat) {
            return (s, 0);
        }
        let mut rest = s;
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

/// Per-side strip counts reported by [`PeelExt::strip_both_ends`].
///
/// `left` counts layers peeled from the **start** of the string, `right`
/// from the **end**. The names are positional, not typographical: they
/// remain meaningful for right-to-left scripts. Prefer the aggregate
/// helpers ([`Sides::total`], [`Sides::is_balanced`]) over field
/// arithmetic when the individual values are not needed.
///
/// The derived [`Ord`] is plain lexicographic `(left, right)` order, kept
/// for `BTreeMap` keys and sorting. It carries no domain meaning — a
/// receipt is not "greater" than another by size; compare
/// [`Sides::total`] for that.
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
    #[must_use = "a receipt that is built and dropped did no work"]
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
    #[inline]
    fn from((left, right): (usize, usize)) -> Self {
        Self { left, right }
    }
}

impl From<Sides> for (usize, usize) {
    #[inline]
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
    #[must_use = "the returned `(rest, removed)` receipt is the result"]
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
    #[must_use = "the stripped string is the result; a discarded `Some` is a lost slice"]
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
    #[must_use = "the returned `(rest, removed)` receipt is the result"]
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
    #[must_use = "the stripped string is the result; a discarded `Some` is a lost slice"]
    fn strip_prefix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str>;

    /// Peels `pat` off **both ends** of `self`, hand-over-hand: each round
    /// takes one layer from the left end, then one from the right end, for
    /// as long as that end has neither refused nor reached its own cap. It
    /// stops when neither end can peel. A refusal stops only *that* end —
    /// the other continues alone up to its own cap.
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
    ///
    /// // `&str` patterns peel whole pattern-lengths off each end
    /// assert_eq!("abXab".strip_both_ends("ab", usize::MAX), ("X", Sides::new(1, 1)));
    /// ```
    #[must_use = "the returned `(rest, removed)` receipt is the result"]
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
    ///
    /// // `&str` patterns: `k` layers of the pattern per side, lockstep
    /// assert_eq!("abab".strip_both_ends_symmetric("ab", usize::MAX), ("", 1));
    /// ```
    #[must_use = "the returned `(rest, removed)` receipt is the result"]
    fn strip_both_ends_symmetric<P: Pat>(&self, pat: P, max_each: usize) -> (&str, usize);
}

impl PeelExt for str {
    #[inline]
    fn trailing_repeats<P: Pat>(&self, pat: P) -> usize {
        match pat.single_byte() {
            Some(b) => scan::trailing_run(self.as_bytes(), b),
            None => general::trailing_repeats(self, pat),
        }
    }

    #[inline]
    fn strip_trailing_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize) {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let len = self.len();
        let (rest, removed) = match pat.single_byte() {
            Some(b) => {
                let removed = scan::trailing_run(self.as_bytes(), b).min(max);
                (&self[..len - removed], removed)
            }
            None => general::strip_trailing_repeats(self, pat, max),
        };
        debug_assert_eq!(len, rest.len() + removed * _pat_len);
        (rest, removed)
    }

    #[inline]
    fn strip_suffix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str> {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let out = match pat.single_byte() {
            Some(b) => {
                if scan::trailing_run(self.as_bytes(), b) >= n {
                    Some(&self[..self.len() - n])
                } else {
                    None
                }
            }
            None => general::strip_suffix_n(self, pat, n),
        };
        if let Some(rest) = out {
            debug_assert_eq!(self.len(), rest.len() + n * _pat_len);
        }
        out
    }

    #[inline]
    fn leading_repeats<P: Pat>(&self, pat: P) -> usize {
        match pat.single_byte() {
            Some(b) => scan::leading_run(self.as_bytes(), b),
            None => general::leading_repeats(self, pat),
        }
    }

    #[inline]
    fn strip_leading_repeats<P: Pat>(&self, pat: P, max: usize) -> (&str, usize) {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let len = self.len();
        let (rest, removed) = match pat.single_byte() {
            Some(b) => {
                let removed = scan::leading_run(self.as_bytes(), b).min(max);
                (&self[removed..], removed)
            }
            None => general::strip_leading_repeats(self, pat, max),
        };
        debug_assert_eq!(len, rest.len() + removed * _pat_len);
        (rest, removed)
    }

    #[inline]
    fn strip_prefix_n<P: Pat>(&self, pat: P, n: usize) -> Option<&str> {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let out = match pat.single_byte() {
            Some(b) => {
                if scan::leading_run(self.as_bytes(), b) >= n {
                    Some(&self[n..])
                } else {
                    None
                }
            }
            None => general::strip_prefix_n(self, pat, n),
        };
        if let Some(rest) = out {
            debug_assert_eq!(self.len(), rest.len() + n * _pat_len);
        }
        out
    }

    #[inline]
    fn strip_both_ends<P: Pat>(&self, pat: P, max_each: usize) -> (&str, Sides) {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let len = self.len();
        let (rest, sides) = match pat.single_byte() {
            Some(b) => {
                let bytes = self.as_bytes();
                let lead = scan::leading_run(bytes, b);
                let trail = scan::trailing_run(bytes, b);
                // `lead == len` means the whole string is the pattern, so the
                // two runs are the same run and the sides compete for it.
                // Otherwise the runs are separated by a non-pattern byte and
                // each side simply saturates its own run, capped per side.
                let (left, right) = if lead == len {
                    let left = max_each.min((len + 1) / 2); // left peels first
                    (left, max_each.min(len - left))
                } else {
                    (max_each.min(lead), max_each.min(trail))
                };
                (&self[left..len - right], Sides::new(left, right))
            }
            None => general::strip_both_ends(self, pat, max_each),
        };
        debug_assert_eq!(len, rest.len() + sides.total() * _pat_len);
        (rest, sides)
    }

    #[inline]
    fn strip_both_ends_symmetric<P: Pat>(&self, pat: P, max_each: usize) -> (&str, usize) {
        // only read by `debug_assert!`
        let _pat_len = pat.pat_len();
        let len = self.len();
        let (rest, k) = match pat.single_byte() {
            Some(b) => {
                let bytes = self.as_bytes();
                let lead = scan::leading_run(bytes, b);
                let trail = scan::trailing_run(bytes, b);
                // all-pattern input: every round eats two layers from one run
                let k = if lead == len {
                    max_each.min(len / 2)
                } else {
                    max_each.min(lead.min(trail))
                };
                (&self[k..len - k], k)
            }
            None => general::strip_both_ends_symmetric(self, pat, max_each),
        };
        debug_assert_eq!(len, rest.len() + 2 * k * _pat_len);
        (rest, k)
    }
}

#[cfg(test)]
mod tests {
    use super::{general, Pat, PeelExt, Sides};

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

    #[test]
    fn both_ends_str_patterns() {
        // `&str` patterns are where overlap and receipts interact most:
        // one layer of "ab" off `"abab"` from each end consumes everything
        assert_eq!("abXab".strip_both_ends("ab", usize::MAX), ("X", Sides::new(1, 1)));
        assert_eq!("abab".strip_both_ends("ab", usize::MAX), ("", Sides::new(1, 1)));
        assert_eq!("abab".strip_both_ends_symmetric("ab", usize::MAX), ("", 1));
        // left refuses ("aa" != "ab"); the right end proceeds alone
        assert_eq!("aab".strip_both_ends("ab", usize::MAX), ("a", Sides::new(0, 1)));
        // a single layer from the left end eats the whole string
        assert_eq!("!!".strip_both_ends("!!", usize::MAX), ("", Sides::new(1, 0)));
        // multibyte `&str` patterns
        assert_eq!("‽x‽".strip_both_ends("‽", usize::MAX), ("x", Sides::new(1, 1)));
        assert_eq!("‽‽‽".strip_both_ends("‽‽", usize::MAX), ("‽", Sides::new(1, 0)));
        assert_eq!("‽‽‽‽".strip_both_ends_symmetric("‽‽", usize::MAX), ("", 1));
        // caps stay per-side for `&str` patterns too
        assert_eq!("abXab".strip_both_ends("ab", 1), ("X", Sides::new(1, 1)));
        assert_eq!("ababab".strip_both_ends("ab", 1), ("ab", Sides::new(1, 1)));
    }

    /// Asserts every method agrees between the byte fast path and the
    /// one-peel-per-call ladder it replaces.
    fn agree<P: Pat + Copy>(text: &str, pat: P, label: &str) {
        assert_eq!(
            text.trailing_repeats(pat),
            general::trailing_repeats(text, pat),
            "trailing_repeats({text:?}, {label})"
        );
        assert_eq!(
            text.leading_repeats(pat),
            general::leading_repeats(text, pat),
            "leading_repeats({text:?}, {label})"
        );
        for max in [0usize, 1, 2, 3, 7, usize::MAX] {
            assert_eq!(
                text.strip_trailing_repeats(pat, max),
                general::strip_trailing_repeats(text, pat, max),
                "strip_trailing_repeats({text:?}, {label}, {max})"
            );
            assert_eq!(
                text.strip_leading_repeats(pat, max),
                general::strip_leading_repeats(text, pat, max),
                "strip_leading_repeats({text:?}, {label}, {max})"
            );
            assert_eq!(
                text.strip_both_ends(pat, max),
                general::strip_both_ends(text, pat, max),
                "strip_both_ends({text:?}, {label}, {max})"
            );
            assert_eq!(
                text.strip_both_ends_symmetric(pat, max),
                general::strip_both_ends_symmetric(text, pat, max),
                "strip_both_ends_symmetric({text:?}, {label}, {max})"
            );
        }
        for n in [0usize, 1, 2, 3, 9] {
            assert_eq!(
                text.strip_suffix_n(pat, n),
                general::strip_suffix_n(text, pat, n),
                "strip_suffix_n({text:?}, {label}, {n})"
            );
            assert_eq!(
                text.strip_prefix_n(pat, n),
                general::strip_prefix_n(text, pat, n),
                "strip_prefix_n({text:?}, {label}, {n})"
            );
        }
    }

    #[test]
    fn fast_paths_agree_with_the_ladder() {
        // the same exhaustive enumeration the `norm` oracle uses, plus the
        // single-byte patterns that actually take the byte paths
        let mut cases = Vec::new();
        for l in 0..=6 {
            for r in 0..=6 {
                let mut s = String::new();
                s.extend(core::iter::repeat('!').take(l));
                s.push('x');
                s.extend(core::iter::repeat('!').take(r));
                cases.push(s);
                cases.push("!".repeat(l));
            }
        }
        cases.push(String::new());
        for text in &cases {
            agree(text, '!', "'!'");
            agree(text, "!", "\"!\"");
            agree(text, "!!", "\"!!\"");
        }
        // one-byte ASCII `&str` against the same byte it scans for
        for text in [".?;,!!!", "!!", "", "!", "!x!!", "‽!!"] {
            agree(text, "!", "\"!\"");
            agree(text, '!', "'!'");
            agree(text, "‽", "\"‽\"");
            agree(text, ".?;", "\".?;\"");
        }
    }

    /// xorshift64* — deterministic, so any failure is reproducible.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    #[test]
    fn properties_hold_on_random_strings() {
        const ALPHABET: [char; 8] = ['.', '!', 'a', 'b', '‽', '¡', ' ', 'ß'];
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for _ in 0..2000 {
            let len = rng.below(24);
            let mut s = String::new();
            for _ in 0..len {
                s.push(ALPHABET[rng.below(ALPHABET.len())]);
            }
            // differential: fast path == ladder, on every method
            agree(&s, '!', "'!'");
            agree(&s, "!", "\"!\"");
            agree(&s, "‽", "\"‽\"");
            agree(&s, "!!", "\"!!\"");
            agree(&s, "ß", "\"ß\"");

            // byte conservation, for both both-ends flavours and every cap
            for max_each in [0usize, 1, 2, 5, usize::MAX] {
                let (rest, sides) = s.strip_both_ends('!', max_each);
                assert_eq!(s.len(), rest.len() + sides.total(), "{s:?} cap={max_each}");
                let (rest, k) = s.strip_both_ends_symmetric('!', max_each);
                assert_eq!(s.len(), rest.len() + 2 * k, "{s:?} cap={max_each}");
            }

            // a full strip leaves nothing peelable behind (idempotence)
            let (rest, _) = s.strip_trailing_repeats('!', usize::MAX);
            assert_eq!(rest.trailing_repeats('!'), 0, "{s:?}");
            let (rest, _) = s.strip_leading_repeats('!', usize::MAX);
            assert_eq!(rest.leading_repeats('!'), 0, "{s:?}");
            // exact-n strips and counted strips agree with each other
            let n = s.trailing_repeats('!');
            if n > 0 {
                assert!(s.strip_suffix_n('!', n).is_some(), "{s:?}");
                assert!(s.strip_suffix_n('!', n + 1).is_none(), "{s:?}");
            }
        }
    }
}
