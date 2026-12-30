//! Byte-exact **golden-vector** regression test — pure Rust, no C, no features.
//!
//! `deflate_raw` must reproduce the committed bytes in `tests/vectors/<name>.bin`, which were
//! captured once from the stock zlib 1.3.1 C oracle. This is the in-repo guard that the encoder
//! stays byte-identical to zlib 1.3.1; to re-verify against a live C oracle (or regenerate /
//! extend these vectors), follow `docs/verifying-against-zlib.md`.

mod common;

use std::path::PathBuf;

#[test]
fn deflate_raw_matches_golden_vectors() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("vectors");

    let mut failures = 0usize;
    for (name, input) in common::golden_corpus() {
        let path = dir.join(format!("{name}.bin"));
        let expected = std::fs::read(&path).unwrap_or_else(|e| {
            panic!(
                "missing golden vector {}: {e}\n\
                 regenerate it with the C oracle per docs/verifying-against-zlib.md",
                path.display()
            )
        });
        let ours = zlib_bitexact_rs::deflate_raw(&input);
        if ours != expected {
            failures += 1;
            let at = ours
                .iter()
                .zip(&expected)
                .position(|(a, b)| a != b)
                .unwrap_or(ours.len().min(expected.len()));
            eprintln!(
                "MISMATCH [{name}] {}-byte input: ours={} bytes, golden={} bytes, first diff @ {at}",
                input.len(),
                ours.len(),
                expected.len(),
            );
        }
    }
    assert_eq!(
        failures, 0,
        "{failures} case(s) diverged from the committed zlib 1.3.1 golden vectors"
    );
}

/// Regression reproducer for `match_start` / `prev_match` subtraction underflow when
/// `fill_window` slides the 32 KiB window (`strstart >= w_size + max_dist`):
/// - `unique_triples(65_275)`: no match before the first slide (`match_start == 0`), matching
///   the incompressible-input crash (`0 - w_size`) without shipping a 46 KiB fixture.
/// - `slide_stale_match`: stale `match_start == 32_767 < w_size` on slide.
/// - `slide_maxdist_match`: live deferred match at exact `MAX_DIST` (`32767 <-> 65273`),
///   wrapping `match_start` to `(IPos)-1` and requiring wrapping subtraction in `tr_tally`.
/// - `slide_maxdist_toofar`: live deferred 4-byte match at `32767 <-> 65273` with
///   `lookahead == 3` after the slide, also exercising the `TOO_FAR` subtraction.
#[test]
fn match_start_underflow_on_window_slide() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("vectors");

    // Zero-match stream: exact output length and FNV-1a 64-bit hash captured from stock zlib 1.3.1.
    let no_match = zlib_bitexact_rs::deflate_raw(&common::unique_triples(65_275));
    let fnv1a = no_match.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(no_match.len(), 46_239);
    assert_eq!(fnv1a, 0x3884_4371_eab6_8fdc);

    for (name, input) in [
        ("slide-stale-match", common::slide_stale_match()),
        ("slide-maxdist-match", common::slide_maxdist_match()),
        ("slide-maxdist-toofar", common::slide_maxdist_toofar()),
    ] {
        let expected = std::fs::read(dir.join(format!("{name}.bin"))).unwrap();
        let ours = zlib_bitexact_rs::deflate_raw(&input);
        assert_eq!(ours, expected, "{name} diverged from zlib 1.3.1");
    }
}
