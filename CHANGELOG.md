## 0.4.0

No API break; the public surface is identical to 0.3.0 and behaviour is
differentially tested against the 0.3.0 ladder.

- **Performance**: one-byte patterns (`'!'`, `"!"`) now peel by scanning raw
  bytes a machine word at a time instead of one `strip_suffix` call per
  layer, and the both-ends methods solve for their receipt in closed form
  instead of looping. On a 1 MiB run of one repeated byte
  (`cargo run --release --example bench`): `trailing_repeats` 2.13 ns/B →
  0.56 ns/B (~3.8×), `strip_both_ends` 2.19 ns/B → 1.22 ns/B (~1.8×).
  Longer patterns keep the one-peel-per-call ladder, which is
  asymptotically optimal.
- `strip_both_ends` no longer re-attempts an end that already refused,
  making the documented "refusals are permanent" an explicit invariant
  instead of a rediscovered one.
- Six methods are now `#[must_use]`: computing a receipt and dropping it is
  a compile error rather than a silent no-op.
- Docs: `strip_both_ends` no longer claims it "stops when an end refuses"
  (only *that* end stops); the derived `Ord` on `Sides` is documented as
  lexicographic bookkeeping, not domain semantics.
- `#[inline]` across the public surface, for cross-crate inlining.
- Tests: `&str` patterns now covered on both both-ends methods; every
  method is differentially tested against the ladder; deterministic
  property tests over mixed ASCII/multibyte input assert byte
  conservation, idempotence and exact-`n` agreement; conservation is
  `debug_assert!`ed at the return sites.
- CI: tag pushes now trigger the workflow (the `publish` job was
  unreachable while `on.push` was limited to `branches: [main]`); added
  MSRV (1.65), bare-metal `no_std`, clippy `-D warnings` and rustdoc
  `-D warnings` jobs, plus `permissions: contents: read` and a
  `concurrency` group.
- Packaging: vendored `LICENSE-MIT` / `LICENSE-APACHE`, excluded `.github/`
  from the crate, added the dependency-free `examples/bench.rs`.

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
