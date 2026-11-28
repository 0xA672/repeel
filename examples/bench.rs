//! A dependency-free benchmark: `cargo run --release --example bench`.
//!
//! The `ladder_*` functions are the hand-rolled loops `repeel` replaces
//! (`while let Some(rest) = rest.strip_suffix(pat)`), so every `ladder` row
//! is the honest "before" for the byte fast paths. Criterion would drag a
//! dev-dependency tree into a crate that advertises zero dependencies; a
//! timing loop with a sink answers the only question that matters here.
//!
//! This is not a CI gate: wall-clock thresholds are flaky. Run it locally
//! before and after touching the peels.

use std::time::{Duration, Instant};

use repeel::PeelExt;

/// Runs `f` `iters` times and returns the mean duration of one call.
///
/// `f` receives the iteration index so a case can vary its input; a pure call
/// on a constant input gets hoisted out of the timing loop otherwise.
fn mean(iters: u32, mut f: impl FnMut(u32) -> usize) -> Duration {
    let mut sink = 0usize;
    for i in 0..iters / 10 + 1 {
        sink = sink.wrapping_add(f(i));
    }
    let start = Instant::now();
    for i in 0..iters {
        sink = sink.wrapping_add(f(i));
    }
    let elapsed = start.elapsed();
    // Defeat dead-code elimination without unstable `core::hint::black_box`
    // (1.66+); the crate's MSRV is 1.65 and this example is built by CI.
    if sink == usize::MAX {
        println!("  (sink saturated after {elapsed:?})");
    }
    elapsed / iters
}

fn report(label: &str, bytes: usize, iters: u32, f: impl FnMut(u32) -> usize) {
    let d = mean(iters, f);
    let ns = d.as_secs_f64() * 1e9;
    println!("{label:<46} {ns:>10.0} ns {:>7.2} ns/B", ns / bytes.max(1) as f64);
}

fn ladder_trailing(s: &str, pat: &str) -> usize {
    let mut n = 0;
    let mut rest = s;
    while let Some(stripped) = rest.strip_suffix(pat) {
        rest = stripped;
        n += 1;
    }
    n
}

/// The 0.3.0 both-ends loop: one `strip_prefix` / `strip_suffix` per layer.
fn ladder_both(s: &str, pat: &str, max_each: usize) -> (usize, usize) {
    let (mut rest, mut left, mut right) = (s, 0, 0);
    loop {
        let mut progressed = false;
        if left < max_each {
            if let Some(next) = rest.strip_prefix(pat) {
                rest = next;
                left += 1;
                progressed = true;
            }
        }
        if right < max_each {
            if let Some(next) = rest.strip_suffix(pat) {
                rest = next;
                right += 1;
                progressed = true;
            }
        }
        if !progressed || (left >= max_each && right >= max_each) {
            break;
        }
    }
    (left, right)
}

fn main() {
    println!("repeel benchmark — long runs are where the byte paths pay off\n");
    println!("{:<46} {:>10} {:>10}", "case", "mean", "per byte");
    println!("{}", "-".repeat(70));

    for &len in &[64usize, 4 * 1024, 1 << 20] {
        let run = "a".repeat(len);
        let iters = if len >= 4096 { 500 } else { 20_000 };
        println!("\nsingle-byte pattern, run of 'a' of {len} bytes");
        report("  trailing_repeats('a')            repeel", len, iters, |_| {
            run.trailing_repeats('a')
        });
        report("  trailing_repeats(\"a\")            repeel", len, iters, |_| {
            run.trailing_repeats("a")
        });
        report("  trailing_repeats('a')            ladder", len, iters, |_| {
            ladder_trailing(&run, "a")
        });
        report("  strip_trailing_repeats('a', MAX) repeel", len, iters, |_| {
            run.strip_trailing_repeats('a', usize::MAX).1
        });
        report("  strip_both_ends('a', MAX)        repeel", len, iters, |_| {
            let (_, sides) = run.strip_both_ends('a', usize::MAX);
            sides.total()
        });
        report("  strip_both_ends(\"a\", MAX)        repeel", len, iters, |_| {
            let (_, sides) = run.strip_both_ends("a", usize::MAX);
            sides.total()
        });
        report("  strip_both_ends('a', MAX)        ladder", len, iters, |_| {
            let (l, r) = ladder_both(&run, "a", usize::MAX);
            l + r
        });
        report("  strip_both_ends_symmetric('a')   repeel", len, iters, |_| {
            run.strip_both_ends_symmetric('a', usize::MAX).1
        });
        report("  strip_both_ends_symmetric('a')   ladder", len, iters, |_| {
            ladder_both(&run, "a", usize::MAX).0.min(len / 2)
        });
    }

    println!("\nlonger patterns take the ladder path in both columns");
    for &len in &[64usize, 4 * 1024, 1 << 20] {
        let iters = if len >= 4096 { 500 } else { 20_000 };
        let ascii = "ab".repeat(len / 2);
        let wide = "‽".repeat(len / 3);
        report(&format!("  trailing_repeats(\"ab\")  {len} B repeel"), len, iters, |_| {
            ascii.trailing_repeats("ab")
        });
        report(&format!("  trailing_repeats(\"ab\")  {len} B ladder"), len, iters, |_| {
            ladder_trailing(&ascii, "ab")
        });
        report(&format!("  trailing_repeats('‽')   {len} B repeel"), len, iters, |_| {
            wide.trailing_repeats('‽')
        });
        report(&format!("  trailing_repeats(\"‽\")   {len} B ladder"), len, iters, |_| {
            ladder_trailing(&wide, "‽")
        });
    }

    println!("\ntypical tails: the motivating shape (short runs)");
    // the input has to vary per iteration, or the call is loop-invariant and
    // the optimizer computes it once (0 ns rows)
    let tails = [".?;,!!!", ".?;,!!", ".?;,", "!!x!!", "x", ".?;,!!!!!"];
    let pick = |i: u32| tails[i as usize % tails.len()];
    report("  trailing_repeats('!')            short tails", 3, 200_000, |i| {
        pick(i).trailing_repeats('!')
    });
    report("  strip_trailing_repeats('!', 2)   short tails", 3, 200_000, |i| {
        pick(i).strip_trailing_repeats('!', 2).1
    });
    report("  strip_suffix_n('!', 1)           short tails", 1, 200_000, |i| {
        usize::from(pick(i).strip_suffix_n('!', 1).is_some())
    });
    report("  strip_both_ends('!', MAX)        short tails", 4, 200_000, |i| {
        let (_, sides) = pick(i).strip_both_ends('!', usize::MAX);
        sides.total()
    });
    report(
        "  strip_both_ends_symmetric('!')   short tails",
        4,
        200_000,
        |i| pick(i).strip_both_ends_symmetric('!', usize::MAX).1,
    );
    println!();
}
