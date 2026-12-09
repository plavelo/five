use crate::{
    emulator::cpu::decoder::{Decoder, MASK_3BIT, MASK_5BIT, MASK_7BIT},
    isa::instruction::{
        Instruction,
        privileged::{
            PrivilegedOpcodeB, PrivilegedOpcodeI, PrivilegedOpcodeJ, PrivilegedOpcodeR,
            PrivilegedOpcodeS, PrivilegedOpcodeU,
        },
    },
};

pub struct PrivilegedDecoder;

impl Decoder for PrivilegedDecoder {
    type OpcodeR = PrivilegedOpcodeR;
    type OpcodeI = PrivilegedOpcodeI;
    type OpcodeS = PrivilegedOpcodeS;
    type OpcodeB = PrivilegedOpcodeB;
    type OpcodeU = PrivilegedOpcodeU;
    type OpcodeJ = PrivilegedOpcodeJ;

    #[allow(clippy::type_complexity)]
    fn decode(
        instruction: u32,
    ) -> Option<
        Instruction<
            Self::OpcodeR,
            Self::OpcodeI,
            Self::OpcodeS,
            Self::OpcodeB,
            Self::OpcodeU,
            Self::OpcodeJ,
        >,
    > {
        let opcode = instruction & MASK_7BIT;
        let funct3 = (instruction >> 12) & MASK_3BIT;
        let funct7 = (instruction >> 25) & MASK_7BIT;
        let rs2 = (instruction >> 20) & MASK_5BIT;
        match opcode {
            0b1110011 => Self::decode_r(
                match funct3 {
                    0b000 => match funct7 {
                        0b0001000 => match rs2 {
                            0b00010 => Some(PrivilegedOpcodeR::Sret),
                            0b00101 => Some(PrivilegedOpcodeR::Wfi),
                            _ => None,
                        },
                        0b0011000 => match rs2 {
                            0b00010 => Some(PrivilegedOpcodeR::Mret),
                            _ => None,
                        },
                        0b0001001 => Some(PrivilegedOpcodeR::SfenceVma),
                        _ => None,
                    },
                    _ => None,
                },
                instruction,
            ),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sret_and_mret_are_decoded() {
        let sret = PrivilegedDecoder::decode(0x1020_0073).unwrap();
        assert!(matches!(
            sret,
            Instruction::TypeR {
                opcode: PrivilegedOpcodeR::Sret,
                ..
            }
        ));
        let mret = PrivilegedDecoder::decode(0x3020_0073).unwrap();
        assert!(matches!(
            mret,
            Instruction::TypeR {
                opcode: PrivilegedOpcodeR::Mret,
                ..
            }
        ));
    }

    #[test]
    fn uret_is_not_decoded() {
        // uret was part of the N extension, which has been removed from the
        // spec, so its encoding is now an illegal instruction.
        assert!(PrivilegedDecoder::decode(0x0020_0073).is_none());
    }
}
