use crate::{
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
        csr::{machine_level::MSTATUS, status::STATUS_TSR},
        instruction::{
            Instruction,
            privileged::{
                PrivilegedOpcodeB, PrivilegedOpcodeI, PrivilegedOpcodeJ, PrivilegedOpcodeR,
                PrivilegedOpcodeS, PrivilegedOpcodeU,
            },
        },
        privileged::{
            cause::{Cause, Exception, ExceptionReturn},
            mode::PrivilegeMode,
        },
    },
};

pub struct PrivilegedExecutor;

impl Executor for PrivilegedExecutor {
    type OpcodeR = PrivilegedOpcodeR;
    type OpcodeI = PrivilegedOpcodeI;
    type OpcodeS = PrivilegedOpcodeS;
    type OpcodeB = PrivilegedOpcodeB;
    type OpcodeU = PrivilegedOpcodeU;
    type OpcodeJ = PrivilegedOpcodeJ;

    fn execute(
        instruction: Instruction<
            PrivilegedOpcodeR,
            PrivilegedOpcodeI,
            PrivilegedOpcodeS,
            PrivilegedOpcodeB,
            PrivilegedOpcodeU,
            PrivilegedOpcodeJ,
        >,
        prv: &PrivilegeMode,
        _: &mut ProgramCounter,
        _: &mut IntegerRegister,
        _: &mut FloatingPointRegister,
        csr: &mut ControlAndStatusRegister,
        _: &mut SystemBus,
    ) -> Result<(), Cause> {
        let Instruction::TypeR {
            opcode,
            rd: _,
            funct3: _,
            rs1: _,
            rs2: _,
            funct7: _,
        } = instruction;
        match opcode {
            PrivilegedOpcodeR::Sret => {
                // sret is allowed in S-mode and M-mode. It is illegal in U-mode,
                // and in S-mode when mstatus.TSR traps it.
                let tsr = (csr.read(MSTATUS) >> STATUS_TSR.start) & 1 == 1;
                match prv {
                    PrivilegeMode::User => Err(Cause::Exception(Exception::IllegalInstruction)),
                    PrivilegeMode::Supervisor if tsr => {
                        Err(Cause::Exception(Exception::IllegalInstruction))
                    }
                    _ => Err(Cause::ExceptionReturn(ExceptionReturn::Supervisor)),
                }
            }
            PrivilegedOpcodeR::Mret => {
                if prv == &PrivilegeMode::Machine {
                    Err(Cause::ExceptionReturn(ExceptionReturn::Machine))
                } else {
                    Err(Cause::Exception(Exception::IllegalInstruction))
                }
            }
            PrivilegedOpcodeR::Wfi => Ok(()), // not yet supported
            PrivilegedOpcodeR::SfenceVma => Ok(()), // not yet supported
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sret(prv: PrivilegeMode, csr: &mut ControlAndStatusRegister) -> Result<(), Cause> {
        PrivilegedExecutor::execute(
            Instruction::TypeR {
                opcode: PrivilegedOpcodeR::Sret,
                rd: 0,
                funct3: 0,
                rs1: 0,
                rs2: 0b00010,
                funct7: 0b0001000,
            },
            &prv,
            &mut ProgramCounter::default(),
            &mut IntegerRegister::default(),
            &mut FloatingPointRegister::default(),
            csr,
            &mut SystemBus::default(),
        )
    }

    fn is_sret(result: Result<(), Cause>) -> bool {
        matches!(
            result,
            Err(Cause::ExceptionReturn(ExceptionReturn::Supervisor))
        )
    }

    fn is_illegal(result: Result<(), Cause>) -> bool {
        matches!(result, Err(Cause::Exception(Exception::IllegalInstruction)))
    }

    #[test]
    fn sret_is_allowed_in_supervisor_and_machine_mode() {
        let mut csr = ControlAndStatusRegister::default();
        assert!(is_sret(sret(PrivilegeMode::Supervisor, &mut csr)));
        assert!(is_sret(sret(PrivilegeMode::Machine, &mut csr)));
        assert!(is_illegal(sret(PrivilegeMode::User, &mut csr)));
    }

    #[test]
    fn tsr_makes_sret_illegal_in_supervisor_mode_only() {
        let mut csr = ControlAndStatusRegister::default();
        csr.write(MSTATUS, 1 << STATUS_TSR.start);
        assert!(is_illegal(sret(PrivilegeMode::Supervisor, &mut csr)));
        assert!(is_sret(sret(PrivilegeMode::Machine, &mut csr)));
    }
}
