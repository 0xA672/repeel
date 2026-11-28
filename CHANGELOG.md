# Changelog
## 0.3.0
**Breaking** (y bump at 0.x): `strip_both_ends` now returns
`(&str, Sides)` instead of `(&str, usize, usize)`. Positional triples are
how `left`/`right` counts get swapped silently; the receipt now carries
named fields. Migration:
```rust
// 0.2.0
let (rest, l, r) = s.strip_both_ends(pat, max_each);
// 0.3.0 — minimal diff
let (rest, sides) = s.strip_both_ends(pat, max_each);
let (l, r) = sides.into();
```
- Added `Sides { left, right }` with `new`, `total`, `is_balanced`,
  `Default`/`Copy`/ordering/hash, and bidirectional `From` tuple interop.
- `strip_both_ends_symmetric` is unchanged: its `k` has one degree of
  freedom and nothing to disambiguate. Single-count methods
  (`leading_`/`trailing_`) are unchanged: their direction lives in the
  method name.
- Doc fix: the "Stripping from both ends" example no longer claims
  `trim_matches` would panic on char patterns (it wouldn't); the real
  difference is that it keeps no counts.
## 0.2.0
- Added `strip_both_ends` / `strip_both_ends_symmetric`.
- Fixed `strip_prefix_n` / `strip_suffix_n` silently succeeding when `n`
  exceeded the repeat count (`?` inside the loop fell through to `Some`).
- Sealed `PeelExt` (`str: Sealed`).
## 0.1.0 (yanked)
- Initial API: `trailing_repeats`, `strip_trailing_repeats`,
  `strip_suffix_n`, and the `leading_` / `strip_prefix_n` mirrors.
