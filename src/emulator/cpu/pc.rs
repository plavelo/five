use crate::emulator::{bus::memory::MEMORY_BASE_ADDRESS, cpu::xlen::Xlen};

pub struct ProgramCounter {
    pc: u64,
    xlen: Xlen,
}

impl Default for ProgramCounter {
    fn default() -> Self {
        Self::new(Xlen::default())
    }
}

impl ProgramCounter {
    pub fn new(xlen: Xlen) -> Self {
        Self {
            pc: MEMORY_BASE_ADDRESS,
            xlen,
        }
    }

    pub fn read(&self) -> u64 {
        self.pc
    }

    pub fn increment(&mut self) {
        self.jump(self.pc.wrapping_add(4));
    }

    pub fn jump(&mut self, address: u64) {
        self.pc = self.xlen.zero_extend(address);
    }

    pub fn jumpr(&mut self, relative_address: i64) {
        self.jump((self.pc as i64).wrapping_add(relative_address) as u64);
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.pc = MEMORY_BASE_ADDRESS;
    }
}
