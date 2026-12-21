//! Exact zero-based frame times shared by assembly holds and gait.

use std::ops::Range;

pub(super) const MAX_SAMPLES: usize = 1_000_000;

#[derive(Clone, Copy)]
pub(super) struct FrameGrid {
    pub(super) fps: f64,
}

impl FrameGrid {
    // Divide once in f64 and round once for storage. Adding rounded frame
    // durations can miss this time by one f32 step even for a single frame.
    pub(super) fn time(self, index: usize) -> f32 {
        (index as f64 / self.fps) as f32
    }

    pub(super) fn held_time(self, previous: f32, index: usize) -> Option<f32> {
        advancing_time(previous, self.time(index))
    }

    pub(super) fn is_prefix(self, times: &[f32]) -> bool {
        times
            .iter()
            .enumerate()
            .all(|(i, &time)| time == self.time(i))
    }

    // Gait infers the interval count from a possibly widened f32 duration.
    // Key times themselves still have to match exactly.
    pub(super) fn intervals(self, duration: f64) -> Option<f64> {
        let intervals = duration * self.fps;
        let tolerance = f64::from(f32::EPSILON) * intervals.abs().max(1.0) * 4.0;
        let rounded = intervals.round();
        (self.fps > 0.0
            && duration > 0.0
            && intervals.is_finite()
            && rounded >= 1.0
            && (intervals - rounded).abs() <= tolerance)
            .then_some(rounded)
    }
}

// The old keys occupy 0..len. Bound both the resulting track length and
// the number of new grid keys accumulated across tracks and clips.
pub(super) fn hold_span(
    len: usize,
    frames: u32,
    generated: usize,
    growth_limit: usize,
) -> Option<Range<usize>> {
    let count = frames as usize;
    let end = len.checked_add(count)?;
    (len != 0
        && end <= MAX_SAMPLES
        && count <= growth_limit
        && generated.checked_add(count)? <= MAX_SAMPLES)
        .then_some(len..end)
}

pub(super) fn advancing_time(previous: f32, candidate: f32) -> Option<f32> {
    (previous.is_finite() && candidate.is_finite() && candidate > previous).then_some(candidate)
}

#[cfg(kani)]
mod round_trip;

#[cfg(kani)]
#[kani::proof]
fn hold_span_covers_every_frame() {
    let (len, frames, generated, limit, j): (usize, u32, usize, usize, u32) = kani::any();
    let count = u128::from(frames);
    let fits = len != 0
        && count <= limit as u128
        && len as u128 + count <= MAX_SAMPLES as u128
        && generated as u128 + count <= MAX_SAMPLES as u128;
    let Some(span) = hold_span(len, frames, generated, limit) else {
        assert!(!fits);
        return;
    };
    assert!(fits);
    assert_eq!(span.start, len);
    assert_eq!(span.len(), frames as usize);
    let last = len - 1;
    assert_eq!(span.end - 1, last + frames as usize);
    if j > 0 && j <= frames {
        let target = last + j as usize;
        assert!(span.contains(&target));
        assert_eq!(span.start + (j - 1) as usize, target);
    }
    kani::cover!(
        len == 4000 && frames == 1 && limit == 4000,
        "long existing grid"
    );
    kani::cover!(len == 11 && frames == 3 && j == 2, "interior held frame");
    kani::cover!(
        generated + span.len() == MAX_SAMPLES && frames > 0,
        "budget boundary"
    );
}

#[cfg(kani)]
#[kani::proof]
fn accepted_times_are_strict_and_unchanged() {
    let (previous, candidate): (f32, f32) = kani::any();
    match advancing_time(previous, candidate) {
        None => {
            assert!(!previous.is_finite() || !candidate.is_finite() || candidate <= previous);
            kani::cover!(
                previous.is_finite() && previous == candidate,
                "collapsed pair"
            );
        }
        Some(t) => {
            assert!(previous.is_finite() && t.is_finite() && t > previous);
            assert_eq!(t.to_bits(), candidate.to_bits());
            kani::cover!(previous > 0.0, "strict pair");
        }
    }
}

#[cfg(kani)]
#[kani::proof]
fn bounded_products_recover_frame_count() {
    let index: usize = kani::any();
    kani::assume(index > 0 && index < MAX_SAMPLES);
    let n = index as f64;

    // DEVELOPMENT.md bounds the rounded duration * fps for every finite
    // assembly grid endpoint. Both ends of this wider interval are exact.
    let product: f64 = kani::any();
    let margin = n * f64::from(f32::EPSILON);
    kani::assume(product >= n - margin && product <= n + margin);

    // With positive inputs, only their product affects the decoder.
    // Multiplication by one passes that arbitrary product through unchanged.
    assert_eq!(FrameGrid { fps: 1.0 }.intervals(product), Some(n));
    kani::cover!(index == 1 && product < n, "below the first frame");
    kani::cover!(
        index == MAX_SAMPLES - 1 && product == n - margin,
        "last frame at the lower bound"
    );
    kani::cover!(
        index == MAX_SAMPLES - 1 && product == n + margin,
        "last frame at the upper bound"
    );
}

#[test]
fn fractional_rate_holds_round_trip_on_the_full_grid() {
    let fps = 30_000.0 / 1_001.0;
    let grid = FrameGrid { fps };
    let mut previous = 0.0;
    for index in 1..MAX_SAMPLES {
        let time = grid.held_time(previous, index).unwrap();
        assert_eq!(
            time.to_bits(),
            ((index as f64 / fps) as f32).to_bits(),
            "frame {index}"
        );
        assert_eq!(grid.intervals(f64::from(time)), Some(index as f64));
        previous = time;
    }
}
