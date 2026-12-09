use crate::isa::register::{SP, ZERO};
use crate::{
    emulator::{bus::memory::MEMORY_SIZE, cpu::xlen::Xlen},
    isa::register::xname,
};
use std::fmt;

pub struct IntegerRegister {
    x: [u64; 32],
    xlen: Xlen,
}

impl Default for IntegerRegister {
    fn default() -> Self {
        Self::new(Xlen::default())
    }
}

impl IntegerRegister {
    pub fn new(xlen: Xlen) -> Self {
        let mut x = [0; 32];
        x[SP] = xlen.sign_extend(MEMORY_SIZE);
        Self { x, xlen }
    }

    pub fn xlen(&self) -> Xlen {
        self.xlen
    }

    /// The address `x[register] + offset`, wrapped to XLEN bits.
    pub fn address(&self, register: usize, offset: i64) -> u64 {
        self.xlen
            .zero_extend(self.readi(register).wrapping_add(offset) as u64)
    }

    pub fn readi(&self, register: usize) -> i64 {
        self.x[register] as i64
    }

    pub fn readu(&self, register: usize) -> u64 {
        self.x[register]
    }

    /// The register value as an unsigned XLEN-bit number.
    pub fn read_zero_extended(&self, register: usize) -> u64 {
        self.xlen.zero_extend(self.x[register])
    }

    pub fn writei(&mut self, register: usize, value: i64) {
        if register != ZERO {
            self.x[register] = self.xlen.sign_extend(value as u64);
        }
    }

    pub fn writeu(&mut self, register: usize, value: u64) {
        if register != ZERO {
            self.x[register] = self.xlen.sign_extend(value);
        }
    }

    pub fn snapshot(&self) -> [u64; 32] {
        self.x
    }

    pub fn diff(&self, other: [u64; 32]) -> Vec<(usize, u64, u64)> {
        let mut result = vec![];
        for (i, x) in self.x.iter().enumerate() {
            let o = other[i];
            if *x != o {
                result.push((i, o, *x));
            }
        }
        result
    }
}

impl fmt::Display for IntegerRegister {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(
            format!(
                "{:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}\n\
                {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}, {:4}:{:16x}",
                xname(0),
                self.readu(0),
                xname(8),
                self.readu(8),
                xname(16),
                self.readu(16),
                xname(24),
                self.readu(24),
                xname(1),
                self.readu(1),
                xname(9),
                self.readu(9),
                xname(17),
                self.readu(17),
                xname(25),
                self.readu(25),
                xname(2),
                self.readu(2),
                xname(10),
                self.readu(10),
                xname(18),
                self.readu(18),
                xname(26),
                self.readu(26),
                xname(3),
                self.readu(3),
                xname(11),
                self.readu(11),
                xname(19),
                self.readu(19),
                xname(27),
                self.readu(27),
                xname(4),
                self.readu(4),
                xname(12),
                self.readu(12),
                xname(20),
                self.readu(20),
                xname(28),
                self.readu(28),
                xname(5),
                self.readu(5),
                xname(13),
                self.readu(13),
                xname(21),
                self.readu(21),
                xname(29),
                self.readu(29),
                xname(6),
                self.readu(6),
                xname(14),
                self.readu(14),
                xname(22),
                self.readu(22),
                xname(30),
                self.readu(30),
                xname(7),
                self.readu(7),
                xname(15),
                self.readu(15),
                xname(23),
                self.readu(23),
                xname(31),
                self.readu(31),
            )
            .as_str(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rv32_writes_are_sign_extended() {
        let mut x = IntegerRegister::new(Xlen::X32);
        x.writeu(1, 0xffff_ffff);
        assert_eq!(x.readu(1), u64::MAX);
        assert_eq!(x.read_zero_extended(1), 0xffff_ffff);
        x.writeu(1, 0x1_0000_0001);
        assert_eq!(x.readu(1), 1);
    }

    #[test]
    fn rv32_addresses_wrap_at_32_bits() {
        let mut x = IntegerRegister::new(Xlen::X32);
        // 0x80000000 is held as 0xffffffff80000000.
        x.writeu(1, 0x8000_0000);
        assert_eq!(x.address(1, 4), 0x8000_0004);
        x.writeu(1, 0xffff_fffc);
        assert_eq!(x.address(1, 8), 4);
    }
}
