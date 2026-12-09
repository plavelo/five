use crate::{
    emulator::{
        bus::SystemBus,
        cpu::{
            csr::ControlAndStatusRegister, executor::Executor, f::FloatingPointRegister,
            pc::ProgramCounter, x::IntegerRegister,
        },
    },
    isa::{
        instruction::{
            Instruction,
            zifencei::{
                ZifenceiOpcodeB, ZifenceiOpcodeI, ZifenceiOpcodeJ, ZifenceiOpcodeR,
                ZifenceiOpcodeS, ZifenceiOpcodeU,
            },
        },
        privileged::{cause::Cause, mode::PrivilegeMode},
    },
};

pub struct ZifenceiExecutor;

impl Executor for ZifenceiExecutor {
    type OpcodeR = ZifenceiOpcodeR;
    type OpcodeI = ZifenceiOpcodeI;
    type OpcodeS = ZifenceiOpcodeS;
    type OpcodeB = ZifenceiOpcodeB;
    type OpcodeU = ZifenceiOpcodeU;
    type OpcodeJ = ZifenceiOpcodeJ;

    // Instruction types this executor does not use are uninhabited, so the
    // `if let` below always matches.
    #[allow(irrefutable_let_patterns)]
    fn execute(
        instruction: Instruction<
            ZifenceiOpcodeR,
            ZifenceiOpcodeI,
            ZifenceiOpcodeS,
            ZifenceiOpcodeB,
            ZifenceiOpcodeU,
            ZifenceiOpcodeJ,
        >,
        _: &PrivilegeMode,
        _: &mut ProgramCounter,
        _: &mut IntegerRegister,
        _: &mut FloatingPointRegister,
        _: &mut ControlAndStatusRegister,
        _: &mut SystemBus,
    ) -> Result<(), Cause> {
        if let Instruction::TypeI {
            opcode,
            rd: _,
            funct3: _,
            rs1: _,
            imm: _,
        } = instruction
        {
            match opcode {
                ZifenceiOpcodeI::FenceI => Ok(()), // not yet supported
            }
        } else {
            Ok(())
        }
    }
}
