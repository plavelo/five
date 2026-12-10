//! Square root of a single-precision value, as computed by `fsqrt.s`.
//!
//! The square root itself comes from the standard library's integer square
//! root, which uses integer arithmetic only. No floating-point instruction is
//! involved, so the result does not depend on the host (x87, a changed
//! rounding mode, flush-to-zero, …). This file only has to round that integer
//! result and set the flags.

use rustc_apfloat::Round;

/// The canonical NaN that RISC-V returns from every operation producing a NaN.
const CANONICAL_NAN: u32 = 0x7fc0_0000;

/// `fflags` bits.
const NV: u64 = 0b10000; // Invalid Operation
const NX: u64 = 0b00001; // Inexact

const SIGN: u32 = 1 << 31;
const EXP_MASK: u32 = 0xff;
const FRAC_BITS: u32 = 23;
const FRAC_MASK: u32 = (1 << FRAC_BITS) - 1;
const QUIET: u32 = 1 << (FRAC_BITS - 1);
const BIAS: i32 = 127;

/// Returns the square root of the single-precision value `bits`, rounded
/// with `rm`, and the `fflags` bits it raises (NV and NX only).
pub fn fsqrt_s(bits: u32, rm: Round) -> (u32, u64) {
    let negative = bits & SIGN != 0;
    let exp = (bits >> FRAC_BITS) & EXP_MASK;
    let frac = bits & FRAC_MASK;

    // Special cases.
    if exp == EXP_MASK && frac != 0 {
        // NaN in, canonical NaN out. A signaling NaN also raises NV.
        let signaling = frac & QUIET == 0;
        return (CANONICAL_NAN, if signaling { NV } else { 0 });
    }
    if bits & !SIGN == 0 {
        // sqrt(±0) = ±0
        return (bits, 0);
    }
    if negative {
        // The square root of a negative number, including -∞, is invalid.
        return (CANONICAL_NAN, NV);
    }
    if exp == EXP_MASK {
        // sqrt(+∞) = +∞
        return (bits, 0);
    }

    // The input is a positive finite nonzero number m * 2^e, where m is an
    // integer. Normalize it so that m has exactly 24 bits (bit 23 set); this
    // also turns subnormals into the same form as normal numbers.
    let (mut m, mut e) = if exp == 0 {
        (frac as u64, 1 - BIAS - FRAC_BITS as i32)
    } else {
        (
            (frac | (1 << FRAC_BITS)) as u64,
            exp as i32 - BIAS - FRAC_BITS as i32,
        )
    };
    let shift = m.leading_zeros() - (64 - 24);
    m <<= shift;
    e -= shift as i32;

    // Make e even so that sqrt(2^e) = 2^(e/2), and move m into [2^24, 2^26).
    // That range is [4^12, 4^13), so after shifting it left by another 24 bits
    // its square root has exactly 25 bits.
    if e % 2 != 0 {
        m <<= 1;
        e -= 1;
    } else {
        m <<= 2;
        e -= 2;
    }
    let n = m << 24; // in [2^48, 2^50)
    let e = e - 24;

    // q = floor(sqrt(n)) has 25 bits: the 24-bit result and one guard bit
    // below it. Whether anything is left below the guard bit is known exactly
    // from q * q != n.
    let q = n.isqrt();
    let guard = q & 1 != 0;
    let sticky = q * q != n;
    let mut mantissa = (q >> 1) as u32; // in [2^23, 2^24)
    // sqrt(m * 2^e) = sqrt(n) * 2^(e/2) ≈ mantissa * 2^(e/2 + 1)
    let mut result_exp = e / 2 + 1;

    // The exact square root is never halfway between two representable
    // values: that would need q odd and q * q == n, but n is even and q * q
    // would be odd. So the guard bit alone decides round to nearest, and
    // ties-to-even and ties-to-max-magnitude give the same result.
    let round_up = match rm {
        Round::NearestTiesToEven | Round::NearestTiesToAway => guard,
        // The result is positive, so rounding up means away from zero.
        Round::TowardPositive => guard || sticky,
        Round::TowardZero | Round::TowardNegative => false,
    };
    if round_up {
        mantissa += 1;
        if mantissa == 1 << 24 {
            mantissa = 1 << 23;
            result_exp += 1;
        }
    }

    // The square root of a positive finite f32 lies between 2^-75 and 2^64,
    // so the result is always a normal number: no overflow or underflow.
    let biased_exp = (result_exp + BIAS + FRAC_BITS as i32) as u32;
    let result = (biased_exp << FRAC_BITS) | (mantissa & FRAC_MASK);
    let flags = if guard || sticky { NX } else { 0 };
    (result, flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_MODES: [Round; 5] = [
        Round::NearestTiesToEven,
        Round::TowardZero,
        Round::TowardNegative,
        Round::TowardPositive,
        Round::NearestTiesToAway,
    ];

    fn sqrt(x: f32, rm: Round) -> (f32, u64) {
        let (bits, flags) = fsqrt_s(x.to_bits(), rm);
        (f32::from_bits(bits), flags)
    }

    #[test]
    fn exact_results_raise_no_flags() {
        for rm in ALL_MODES {
            assert_eq!(sqrt(4.0, rm), (2.0, 0));
            assert_eq!(sqrt(1.0, rm), (1.0, 0));
            assert_eq!(sqrt(0.25, rm), (0.5, 0));
            assert_eq!(sqrt(2.0f32.powi(100), rm), (2.0f32.powi(50), 0));
        }
    }

    #[test]
    fn inexact_results_follow_the_rounding_mode() {
        // sqrt(2) = 1.41421356... lies between 0x3fb504f3 and 0x3fb504f4,
        // closer to the lower one.
        let below = 0x3fb5_04f3;
        let above = 0x3fb5_04f4;
        let expected = [
            (Round::NearestTiesToEven, below),
            (Round::TowardZero, below),
            (Round::TowardNegative, below),
            (Round::TowardPositive, above),
            (Round::NearestTiesToAway, below),
        ];
        for (rm, bits) in expected {
            assert_eq!(fsqrt_s(2.0f32.to_bits(), rm), (bits, NX));
        }
        // sqrt(3) = 1.7320508... lies between 0x3fddb3d7 and 0x3fddb3d8,
        // closer to the lower one.
        assert_eq!(
            fsqrt_s(3.0f32.to_bits(), Round::NearestTiesToEven),
            (0x3fdd_b3d7, NX)
        );
        assert_eq!(
            fsqrt_s(3.0f32.to_bits(), Round::TowardPositive),
            (0x3fdd_b3d8, NX)
        );
    }

    #[test]
    fn zeros_and_infinity_are_returned_as_is() {
        for rm in ALL_MODES {
            assert_eq!(fsqrt_s(0x0000_0000, rm), (0x0000_0000, 0));
            assert_eq!(fsqrt_s(0x8000_0000, rm), (0x8000_0000, 0));
            assert_eq!(fsqrt_s(0x7f80_0000, rm), (0x7f80_0000, 0));
        }
    }

    #[test]
    fn invalid_inputs_return_the_canonical_nan() {
        for rm in ALL_MODES {
            // Negative numbers and -∞ raise NV.
            assert_eq!(fsqrt_s((-1.0f32).to_bits(), rm), (CANONICAL_NAN, NV));
            assert_eq!(fsqrt_s(0x8000_0001, rm), (CANONICAL_NAN, NV));
            assert_eq!(fsqrt_s(0xff80_0000, rm), (CANONICAL_NAN, NV));
            // A quiet NaN, of either sign and with any payload, raises nothing.
            assert_eq!(fsqrt_s(0x7fc0_0000, rm), (CANONICAL_NAN, 0));
            assert_eq!(fsqrt_s(0xffc1_2345, rm), (CANONICAL_NAN, 0));
            // A signaling NaN raises NV.
            assert_eq!(fsqrt_s(0x7f80_0001, rm), (CANONICAL_NAN, NV));
            assert_eq!(fsqrt_s(0xffa0_0000, rm), (CANONICAL_NAN, NV));
        }
    }

    #[test]
    fn subnormal_inputs_give_normal_results() {
        // The smallest subnormal is 2^-149, and sqrt(2^-149) = sqrt(2) * 2^-75,
        // which rounds to the same significand as sqrt(2).
        assert_eq!(
            fsqrt_s(0x0000_0001, Round::NearestTiesToEven),
            (0x1a35_04f3, NX)
        );
        // 2^-148 is a subnormal with an exact square root 2^-74.
        assert_eq!(
            fsqrt_s(0x0000_0002, Round::NearestTiesToEven),
            (2.0f32.powi(-74).to_bits(), 0)
        );
    }

    #[test]
    fn rounding_up_can_carry_into_the_exponent() {
        // The largest f32 below 4.0 has a square root just below 2.0, above
        // the largest f32 below 2.0. Rounding up carries into the exponent.
        let x = f32::from_bits(4.0f32.to_bits() - 1);
        let below_two = f32::from_bits(2.0f32.to_bits() - 1);
        assert_eq!(sqrt(x, Round::TowardPositive), (2.0, NX));
        assert_eq!(sqrt(x, Round::TowardZero), (below_two, NX));
    }

    #[test]
    fn largest_input() {
        // sqrt(f32::MAX) is just below 2^64.
        let (bits, flags) = fsqrt_s(f32::MAX.to_bits(), Round::TowardZero);
        assert_eq!(bits, 0x5f7f_ffff);
        assert_eq!(flags, NX);
    }

    /// Checks every f32 input in every rounding mode against the square root
    /// of rustc_apfloat#45, an independent software implementation.
    ///
    /// It takes several minutes, so it is ignored by default (and in CI).
    /// Run it with:
    ///
    /// ```text
    /// cargo test --release --lib exhaustive -- --ignored
    /// ```
    #[test]
    #[ignore = "slow: checks all 2^32 inputs in all rounding modes"]
    fn exhaustive() {
        use reference::{Float, Round as RefRound, ieee::Single};

        fn reference(bits: u32, rm: Round) -> (u32, u64) {
            // rustc_apfloat#45 does not support ties-to-max-magnitude. A
            // square root is never a tie, so it equals ties-to-even.
            let rm = match rm {
                Round::NearestTiesToEven | Round::NearestTiesToAway => RefRound::NearestTiesToEven,
                Round::TowardZero => RefRound::TowardZero,
                Round::TowardNegative => RefRound::TowardNegative,
                Round::TowardPositive => RefRound::TowardPositive,
            };
            let result = Single::from_bits(bits as u128).sqrt(rm);
            let status = result.status.bits();
            let mut flags = 0;
            if status & 0b00001 != 0 {
                flags |= NV;
            }
            if status & 0b10000 != 0 {
                flags |= NX;
            }
            // rustc_apfloat keeps the NaN payload; RISC-V always returns the
            // canonical NaN.
            let bits = if result.value.is_nan() {
                CANONICAL_NAN
            } else {
                result.value.to_bits() as u32
            };
            (bits, flags)
        }

        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let chunk = (1u64 << 32).div_ceil(threads as u64);
        std::thread::scope(|scope| {
            for t in 0..threads as u64 {
                scope.spawn(move || {
                    let start = t * chunk;
                    let end = ((t + 1) * chunk).min(1 << 32);
                    for bits in start..end {
                        let bits = bits as u32;
                        for rm in ALL_MODES {
                            let actual = fsqrt_s(bits, rm);
                            let expected = reference(bits, rm);
                            assert_eq!(
                                actual, expected,
                                "input {bits:#010x}, {rm:?}: (result, fflags)"
                            );
                        }
                    }
                });
            }
        });
    }
}
