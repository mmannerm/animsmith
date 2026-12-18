//! Check the arithmetic before reservation. Never construct a pose grid here.

use super::{SamplingCost, SamplingError, SamplingLimits};

// Independent of the implementation's size_of calls and policy constants.
// A cell stores 10 local TRS, 16 matrix and 4 rotation components, all f32.
const CELL_BYTES: u128 = (10 + 16 + 4) * 4;

fn within_limits(frames: usize, bytes: u128, evaluations: u128) -> bool {
    frames <= 1_000_000 && bytes <= 268_435_456 && evaluations <= 8_000_000
}

// Both admission harnesses unwind the three resources and the loop exit.
#[kani::proof]
#[kani::unwind(4)]
fn grid_admission() {
    let (frames, bones, tracks): (usize, usize, usize) = kani::any();
    let cells = frames as u128 * bones as u128;
    let evaluations = frames as u128 * tracks as u128;
    let result = SamplingCost::checked(frames, bones, tracks)
        .and_then(|cost| cost.admit(SamplingLimits::DEFAULT, false).map(|()| cost));
    // Two usize factors fit in u128 but multiplying by the cell width
    // could overflow even that. The clamp is already far above the budget
    // and cannot change an admission decision or any admitted byte count.
    let bytes = cells.min(usize::MAX as u128) * CELL_BYTES + frames as u128 * 4;
    let fits = within_limits(frames, bytes, evaluations);
    assert_eq!(result.is_ok(), fits);
    if let Ok(cost) = result {
        assert_eq!(cost.bytes as u128, bytes);
        assert_eq!(cost.frames, frames);
        assert_eq!(cost.pose_cells as u128, cells);
        assert_eq!(cost.track_evaluations as u128, evaluations);
    }
    kani::cover!(fits && cells > 0 && tracks > 0);
    kani::cover!(cells > usize::MAX as u128);
    kani::cover!(evaluations > usize::MAX as u128 && bones == 0);
}

#[kani::proof]
fn grid_bytes() {
    let (frames, cells): (usize, usize) = kani::any();
    let bytes = cells as u128 * CELL_BYTES + frames as u128 * 4;
    let result = SamplingCost::retained_bytes(frames, cells);
    assert_eq!(result.is_some(), bytes <= isize::MAX as u128);
    if let Some(actual) = result {
        assert_eq!(actual as u128, bytes);
    }
    kani::cover!(bytes == isize::MAX as u128 + 1);
    kani::cover!(bytes > usize::MAX as u128);
}

fn arbitrary_cost() -> SamplingCost {
    SamplingCost {
        frames: kani::any(),
        pose_cells: kani::any(),
        track_evaluations: kani::any(),
        bytes: kani::any(),
    }
}

#[kani::proof]
fn cache_sum() {
    let a = arbitrary_cost();
    let b = arbitrary_cost();
    let frames = a.frames as u128 + b.frames as u128;
    let cells = a.pose_cells as u128 + b.pose_cells as u128;
    let evaluations = a.track_evaluations as u128 + b.track_evaluations as u128;
    let bytes = a.bytes as u128 + b.bytes as u128;
    let largest = frames.max(cells).max(evaluations).max(bytes);
    let result = a.checked_add(b);
    assert_eq!(result.is_ok(), largest <= usize::MAX as u128);
    if let Ok(cost) = result {
        assert_eq!(cost.frames as u128, frames);
        assert_eq!(cost.pose_cells as u128, cells);
        assert_eq!(cost.track_evaluations as u128, evaluations);
        assert_eq!(cost.bytes as u128, bytes);
    } else {
        assert!(matches!(result, Err(SamplingError::SizeOverflow)));
    }
    kani::cover!(largest == usize::MAX as u128);
    kani::cover!(largest > usize::MAX as u128);
}

#[kani::proof]
#[kani::unwind(4)]
fn grid_and_cache_limits() {
    let cost = arbitrary_cost();
    let cache: bool = kani::any();
    let result = cost.admit(SamplingLimits::DEFAULT, cache);
    let admitted = result.is_ok();
    assert_eq!(
        admitted,
        within_limits(
            cost.frames,
            cost.bytes as u128,
            cost.track_evaluations as u128
        )
    );
    if !admitted {
        assert!(matches!(result, Err(SamplingError::LimitExceeded { .. })));
    }
    kani::cover!(admitted && cost.frames == 1_000_000);
    kani::cover!(admitted && cost.bytes == 268_435_456);
    kani::cover!(admitted && cost.track_evaluations == 8_000_000);
    kani::cover!(!admitted && cache);
    kani::cover!(!admitted && !cache);
}
