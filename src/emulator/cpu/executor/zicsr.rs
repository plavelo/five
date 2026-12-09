use crate::{
    bitops::MASK_12BIT,
    emulator::{
        bus::SystemBus,
        cpu::{
            csr::{ControlAndStatusRegister, Csr},
            executor::Executor,
            f::FloatingPointRegister,
            pc::ProgramCounter,
            x::IntegerRegister,
        },
    },
    isa::{
        instruction::{
            Instruction,
            zicsr::{
                ZicsrOpcodeB, ZicsrOpcodeI, ZicsrOpcodeJ, ZicsrOpcodeR, ZicsrOpcodeS, ZicsrOpcodeU,
            },
        },
        privileged::{
            cause::{Cause, Exception},
            mode::PrivilegeMode,
        },
    },
};

pub struct ZicsrExecutor;

impl Executor for ZicsrExecutor {
    type OpcodeR = ZicsrOpcodeR;
    type OpcodeI = ZicsrOpcodeI;
    type OpcodeS = ZicsrOpcodeS;
    type OpcodeB = ZicsrOpcodeB;
    type OpcodeU = ZicsrOpcodeU;
    type OpcodeJ = ZicsrOpcodeJ;

    fn execute(
        instruction: Instruction<
            ZicsrOpcodeR,
            ZicsrOpcodeI,
            ZicsrOpcodeS,
            ZicsrOpcodeB,
            ZicsrOpcodeU,
            ZicsrOpcodeJ,
        >,
        _: &PrivilegeMode,
        _: &mut ProgramCounter,
        x: &mut IntegerRegister,
        _: &mut FloatingPointRegister,
        csr: &mut ControlAndStatusRegister,
        _: &mut SystemBus,
    ) -> Result<(), Cause> {
        let Instruction::TypeI {
            opcode,
            rd,
            funct3: _,
            rs1,
            imm,
        } = instruction;
        let address = imm & MASK_12BIT;
        // Accessing a CSR that is not implemented raises an illegal instruction
        // exception, and neither rd nor any CSR is changed.
        if !csr.contains(address) {
            return Err(Cause::Exception(Exception::IllegalInstruction));
        }
        match opcode {
            ZicsrOpcodeI::Csrrw => x.writeu(rd, csr.csrrw(address, x.readu(rs1))),
            ZicsrOpcodeI::Csrrs => x.writeu(rd, csr.csrrs(address, x.readu(rs1))),
            ZicsrOpcodeI::Csrrc => x.writeu(rd, csr.csrrc(address, x.readu(rs1))),
            ZicsrOpcodeI::Csrrwi => x.writeu(rd, csr.csrrw(address, rs1 as u64)),
            ZicsrOpcodeI::Csrrsi => x.writeu(rd, csr.csrrs(address, rs1 as u64)),
            ZicsrOpcodeI::Csrrci => x.writeu(rd, csr.csrrc(address, rs1 as u64)),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::isa::csr::machine_level::MSCRATCH;

    fn csrrw(
        csr: &mut ControlAndStatusRegister,
        x: &mut IntegerRegister,
        address: u64,
    ) -> Result<(), Cause> {
        ZicsrExecutor::execute(
            Instruction::TypeI {
                opcode: ZicsrOpcodeI::Csrrw,
                rd: 1,
                funct3: 0b001,
                rs1: 2,
                imm: address,
            },
            &PrivilegeMode::Machine,
            &mut ProgramCounter::default(),
            x,
            &mut FloatingPointRegister::default(),
            csr,
            &mut SystemBus::default(),
        )
    }

    #[test]
    fn unknown_csr_raises_illegal_instruction() {
        // 0x744 is mnstatus (Smrnmi), which is not implemented.
        let mut csr = ControlAndStatusRegister::default();
        let mut x = IntegerRegister::default();
        x.writeu(1, 0xdead);
        x.writeu(2, 8);
        let result = csrrw(&mut csr, &mut x, 0x744);
        assert!(matches!(
            result,
            Err(Cause::Exception(Exception::IllegalInstruction))
        ));
        assert_eq!(x.readu(1), 0xdead);
    }

    #[test]
    fn removed_n_extension_csrs_raise_illegal_instruction() {
        // ustatus, utvec, uepc and sedeleg were removed with the N extension.
        for address in [0x000, 0x005, 0x041, 0x102] {
            let mut csr = ControlAndStatusRegister::default();
            let mut x = IntegerRegister::default();
            let result = csrrw(&mut csr, &mut x, address);
            assert!(
                matches!(result, Err(Cause::Exception(Exception::IllegalInstruction))),
                "{address:#x}"
            );
        }
    }

    #[test]
    fn known_csr_is_accessed() {
        let mut csr = ControlAndStatusRegister::default();
        let mut x = IntegerRegister::default();
        x.writeu(2, 0x1234);
        assert!(csrrw(&mut csr, &mut x, MSCRATCH).is_ok());
        assert_eq!(csr.read(MSCRATCH), 0x1234);
    }
}
