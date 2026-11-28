# repeel
`std` gives you `strip_suffix` (peels one layer, tells you whether it worked)
and `trim_end_matches` (peels *all* layers, tells you nothing). `repeel`
fills the gap between the two — **counted peeling**:
- `trailing_repeats(pat)` — how many repetitions sit at the end?
- `strip_trailing_repeats(pat, max)` — peel up to `max`, get `(rest, removed)`.
- `strip_suffix_n(pat, n)` — peel exactly `n` layers, or get `None`.
- `strip_both_ends(pat, max_each)` — hand-over-hand both ends, get `(rest, Sides { left, right })`.
- `strip_both_ends_symmetric(pat, max_each)` — lockstep both ends, get `(rest, k)`.
…plus the `leading_` mirrors for the other end.
Patterns are either `char` (`'!'`) or `&str` (`"‽‽"`); multibyte is fully
supported.
## Example
Split a run of trailing `!` into "remaining text" and "was the run odd?":
```rust
use repeel::PeelExt;
fn norm(text: &str) -> (&str, bool) {
    let n = text.trailing_repeats('!');
    let take = match n { 0 | 1 => n, 2 => 1, _ => 2 };
    (text.strip_trailing_repeats('!', take).0, matches!(n, 1 | 3..))
}
assert_eq!(norm(".?;,!!!"), (".?;,!", true));
assert_eq!(norm(".?;,!!" ), (".?;,!", false));
assert_eq!(norm(".?;,!"), (".?;,", true));
```
## Semantics
- One "repeat" = one more successful `strip_suffix` / `strip_prefix`.
  Patterns may overlap themselves: `"!!!"`.trailing_repeats("!!") is `1`.
- An empty pattern matches infinitely often, so it never counts as a repeat.
- Both-ends methods: hand-over-hand (`strip_both_ends`) wins the odd layer
  to the left; lockstep (`strip_both_ends_symmetric`) rolls back any round
  where one side refuses. Receipts are `Sides` values, not tuples.
- No panics, no allocations, no `unsafe`; `no_std`, zero dependencies.
- MSRV 1.65 (only the tests use `let ... else`).
## Performance
A one-byte pattern is peeled by scanning bytes a machine word at a time, and
the both-ends methods compute their receipt in closed form instead of
looping; longer patterns take one `strip_suffix`/`strip_prefix` per layer.
Measured on a 1 MiB run of one repeated byte against the hand-rolled strip
ladder (`cargo run --release --example bench`):

| case | ladder | `repeel` |
|------|--------|----------|
| `trailing_repeats('a')` | 2.13 ns/B | 0.56 ns/B |
| `strip_both_ends('a', MAX)` | 2.19 ns/B | 1.22 ns/B |

Semantics are identical either way — the byte paths are differentially
tested against the ladder on every enumerated input.
License: MIT OR Apache-2.0.
