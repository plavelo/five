use std::ops::Range;

// Bit ranges of the status register fields. The end is exclusive, so a
// one-bit field at bit n is n..n + 1.

pub const STATUS_UIE: Range<usize> = 0..1;
pub const STATUS_SIE: Range<usize> = 1..2;
pub const STATUS_MIE: Range<usize> = 3..4;
pub const STATUS_UPIE: Range<usize> = 4..5;
pub const STATUS_SPIE: Range<usize> = 5..6;
pub const STATUS_MPIE: Range<usize> = 7..8;
pub const STATUS_SPP: Range<usize> = 8..9;
pub const STATUS_MPP: Range<usize> = 11..13;
#[allow(dead_code)]
pub const STATUS_FS: Range<usize> = 13..15;
#[allow(dead_code)]
pub const STATUS_XS: Range<usize> = 15..17;
#[allow(dead_code)]
pub const STATUS_MPRV: Range<usize> = 17..18;
#[allow(dead_code)]
pub const STATUS_SUM: Range<usize> = 18..19;
#[allow(dead_code)]
pub const STATUS_MXR: Range<usize> = 19..20;
#[allow(dead_code)]
pub const STATUS_TVM: Range<usize> = 20..21;
#[allow(dead_code)]
pub const STATUS_TW: Range<usize> = 21..22;
#[allow(dead_code)]
pub const STATUS_TSR: Range<usize> = 22..23;
#[allow(dead_code)]
pub const STATUS_UXL: Range<usize> = 32..34;
#[allow(dead_code)]
pub const STATUS_SXL: Range<usize> = 34..36;
#[allow(dead_code)]
pub const STATUS_SD: Range<usize> = 63..64;
