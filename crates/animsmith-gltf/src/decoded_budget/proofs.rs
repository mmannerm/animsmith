//! Prove one arbitrary transition from any valid prior usage. Together
//! with the empty initial state this covers any sequence of charges.
use super::DecodedAccessorBudget;
use glam::{Mat4, Quat, Vec3};

#[kani::proof]
fn decoded_charge() {
    let initial = DecodedAccessorBudget::default();
    assert_eq!(initial.bytes, 0);
    assert_eq!(initial.max_bytes, 268_435_456);

    let (used, limit, count): (usize, usize, usize) = kani::any();
    kani::assume(used <= limit);
    let mut budget = DecodedAccessorBudget {
        bytes: used,
        max_bytes: limit,
    };
    // Exercise each destination type, including normalized and widened data.
    // Widths here describe decoded storage, independent of source encoding.
    let (result, width) = match kani::any::<u8>() {
        0 => (budget.try_charge::<f32>(count), 4),
        1 => (budget.try_charge::<u32>(count), 4),
        2 => (budget.try_charge::<[f32; 2]>(count), 8),
        3 => (budget.try_charge::<[u16; 4]>(count), 8),
        4 => (budget.try_charge::<Vec3>(count), 12),
        5 => (budget.try_charge::<Quat>(count), 16),
        6 => (budget.try_charge::<[f32; 4]>(count), 16),
        _ => (budget.try_charge::<Mat4>(count), 64),
    };
    let request = count as u128 * width;
    let total = used as u128 + request;
    let fits = request <= isize::MAX as u128 && total <= limit as u128;
    let admitted = result.is_some();
    assert_eq!(admitted, fits);
    assert_eq!(
        budget.bytes as u128,
        if fits { total } else { used as u128 }
    );
    assert_eq!(budget.max_bytes, limit);
    kani::cover!(admitted && count > 0 && used > 0 && total == limit as u128);
    kani::cover!(!admitted && total == limit as u128 + 1);
    kani::cover!(!admitted && request > usize::MAX as u128);
    kani::cover!(!admitted && request <= isize::MAX as u128 && total > usize::MAX as u128);
    kani::cover!(!admitted && request > isize::MAX as u128 && total <= limit as u128);
}
