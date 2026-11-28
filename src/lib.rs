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

/// Counted, repeated suffix/prefix stripping for [`str`].
///
/// See the [crate docs](crate) for the exact semantics: overlapping
/// patterns, empty patterns, and the guarantee that nothing here panics.
pub trait PeelExt {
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
            rest = pat.cut_suffix(rest)?;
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
            rest = pat.cut_prefix(rest)?;
        }
        Some(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::PeelExt;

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
}
