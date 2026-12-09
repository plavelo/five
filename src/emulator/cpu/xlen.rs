/// The width of the integer registers, which also sets the width of addresses.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Xlen {
    /// RV32: registers hold 32-bit values, kept sign-extended to 64 bits.
    X32,
    #[default]
    X64,
}

impl Xlen {
    pub fn bits(self) -> u32 {
        match self {
            Xlen::X32 => 32,
            Xlen::X64 => 64,
        }
    }

    /// The shift amount of a shift instruction: the low log2(XLEN) bits.
    pub fn shift_amount(self, value: u64) -> u32 {
        (value & (self.bits() as u64 - 1)) as u32
    }

    /// Sign-extends the low XLEN bits of `value`, the form registers hold.
    pub fn sign_extend(self, value: u64) -> u64 {
        match self {
            Xlen::X32 => value as u32 as i32 as i64 as u64,
            Xlen::X64 => value,
        }
    }

    /// Keeps the low XLEN bits of `value`, the form addresses take.
    pub fn zero_extend(self, value: u64) -> u64 {
        match self {
            Xlen::X32 => value as u32 as u64,
            Xlen::X64 => value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_extend_keeps_low_32_bits_in_rv32() {
        assert_eq!(Xlen::X32.sign_extend(0x1_8000_0000), 0xffff_ffff_8000_0000);
        assert_eq!(Xlen::X32.sign_extend(0x1_7fff_ffff), 0x7fff_ffff);
        assert_eq!(Xlen::X64.sign_extend(0x1_8000_0000), 0x1_8000_0000);
    }

    #[test]
    fn zero_extend_keeps_low_32_bits_in_rv32() {
        assert_eq!(Xlen::X32.zero_extend(0xffff_ffff_8000_0000), 0x8000_0000);
        assert_eq!(
            Xlen::X64.zero_extend(0xffff_ffff_8000_0000),
            0xffff_ffff_8000_0000
        );
    }

    #[test]
    fn shift_amount_uses_log2_xlen_bits() {
        assert_eq!(Xlen::X32.shift_amount(0x3f), 0x1f);
        assert_eq!(Xlen::X64.shift_amount(0x7f), 0x3f);
    }
}
