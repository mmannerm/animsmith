//! Error bounds for assembly endpoints. See DEVELOPMENT.md for the link
//! between the integer model and the two binary64 operations in FrameGrid.

use super::{FrameGrid, MAX_SAMPLES};

const LEADING_BIT: u64 = 1 << 52;

fn check_error(n: f64, product: f64) {
    assert!((product - n).abs() < 0.06);
    // Exactly the precondition of bounded_products_recover_frame_count.
    let margin = n * f64::from(f32::EPSILON);
    assert!(product >= n - margin && product <= n + margin);
}

#[kani::proof]
fn rounding_bounds_frame_product() {
    let index: usize = kani::any();
    let fps: f64 = kani::any();
    kani::assume(index > 0 && index < MAX_SAMPLES);
    kani::assume(fps > 0.0 && fps <= 1000.0);

    // Rates below 2^-128 put even frame one beyond the f32 range.
    let rate_exp = (fps.to_bits() >> 52) as i32 - 1023;
    if rate_exp < -128 {
        kani::cover!(fps == f64::from_bits(1), "subnormal rate");
        return;
    }

    // fps = r * 2^(rate_exp - 52). Normalize the exact quotient so its
    // integer significand is in [2^52, 2^53), including across a power of two.
    let r = LEADING_BIT | (fps.to_bits() & (LEADING_BIT - 1));
    let k = index.ilog2();
    let borrow = ((index as u64) << (52 - k)) < r;
    let shift = 104 - k + u32::from(borrow);
    let d = (index as u128) << shift;
    assert!(d >= u128::from(r) << 52 && d < u128::from(r) << 53);
    let exp = k as i32 - rate_exp - i32::from(borrow);
    assert!(exp >= -10);
    if exp > 127 {
        kani::cover!(index == MAX_SAMPLES - 1, "quotient exceeds f32 range");
        return;
    }

    // The true pair satisfies d = q*r + rem. Check a superset by letting
    // q and rem vary independently over their entire possible ranges.
    let q = LEADING_BIT | (kani::any::<u64>() & (LEADING_BIT - 1));
    let rem: u64 = kani::any();
    kani::assume(rem < r);

    // Round the division to nearest, ties to even, then use Rust's f32 cast.
    // Adding the significand to this base handles a carry into the next exponent.
    let up = 2 * rem > r || (2 * rem == r && q & 1 != 0);
    let base = ((exp + 1023 - 1) as u64) << 52;
    let stored = f64::from_bits(base + q + u64::from(up)) as f32;
    if !stored.is_finite() {
        assert!(exp == 127);
        kani::cover!(exp == 127, "cast overflow at the largest exponent");
        return;
    }

    // Express the widened timestamp in units of 2^(exp - 52).
    let bits = f64::from(stored).to_bits();
    assert!(bits >= base + LEADING_BIT && bits <= base + 2 * LEADING_BIT);
    let units = bits - base;
    let distance = units.abs_diff(q);
    assert!(distance <= (1 << 28) + 1);

    // For the true pair, units*r = d + (units - q)*r - rem. Evaluate
    // the right side for every pair, then round once and rescale exactly.
    let delta = u128::from(distance) * u128::from(r);
    let scaled = (if units < q { d - delta } else { d + delta }) - u128::from(rem);
    assert!(scaled >= 1 << 103 && scaled < 1 << 107);
    let scale = f64::from_bits((1023 - u64::from(shift)) << 52);
    let product = (scaled as f64) * scale;
    let n = index as f64;
    check_error(n, product);
    kani::cover!(index == 1 && fps == 1000.0, "first frame at maximum rate");
    kani::cover!(index == MAX_SAMPLES - 1 && product > n, "last frame above");
    kani::cover!(index == MAX_SAMPLES - 1 && product < n, "last frame below");
}

// Run both production methods with the original operands. Holding just
// the significand fixed makes symbolic division tractable for these rates.
fn check_family(sample: f64) {
    let index: usize = kani::any();
    let biased: u16 = kani::any();
    kani::assume(index > 0 && index < MAX_SAMPLES);
    kani::assume(biased >= 1 && biased <= 1023 + 9);
    let fps = f64::from_bits((u64::from(biased) << 52) | (sample.to_bits() & (LEADING_BIT - 1)));
    assert!(fps > 0.0 && fps <= 1000.0);
    let grid = FrameGrid { fps };
    let time = grid.time(index);
    // These four families have no endpoint in the narrow interval that
    // rounds up to infinity just below 2^128. Check this for every index.
    let limit = f64::from_bits((1023 + 128) << 52);
    assert_eq!(time.is_finite(), (index as f64) < fps * limit);
    if time.is_finite() {
        let duration = f64::from(time);
        check_error(index as f64, duration * fps);
        assert_eq!(grid.intervals(duration), Some(index as f64));
        kani::cover!(
            index == MAX_SAMPLES - 1 && fps == sample,
            "last frame at sample rate"
        );
    } else {
        assert_eq!(time, f32::INFINITY);
        assert!(grid.held_time(0.0, index).is_none());
        kani::cover!(index == 1 && biased == 1, "overflow at first frame");
    }
}

#[kani::proof]
fn round_trip_24_fps_family() {
    check_family(24.0);
}

#[kani::proof]
fn round_trip_25_fps_family() {
    check_family(25.0);
}

#[kani::proof]
fn round_trip_30_fps_family() {
    check_family(30.0);
}

#[kani::proof]
fn round_trip_32_fps_family() {
    check_family(32.0);
}
