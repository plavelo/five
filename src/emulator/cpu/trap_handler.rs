use crate::{
    emulator::cpu::csr::{ControlAndStatusRegister, Csr},
    isa::{
        csr::{machine_level::*, status::*, supervisor_level::*},
        privileged::{
            cause::{Cause, Exception, ExceptionReturn},
            mode::PrivilegeMode,
        },
    },
};
use std::ops::Range;

/// Traps go to M-mode unless medeleg/mideleg delegates them to S-mode. They
/// never go to U-mode: user-level traps were part of the N extension, which
/// was removed from the privileged spec in version 1.12.
fn delegated_privilege_mode(
    csr: &mut ControlAndStatusRegister,
    cause: &Cause,
    current_privilege_mode: PrivilegeMode,
) -> PrivilegeMode {
    // A trap never moves to a less privileged mode, so traps taken in M-mode
    // stay in M-mode whatever medeleg/mideleg say.
    if current_privilege_mode == PrivilegeMode::Machine {
        return PrivilegeMode::Machine;
    }
    let deleg_address = if cause.is_interrupt() {
        MIDELEG
    } else {
        MEDELEG
    };
    let code = cause.exception_code();
    if ((csr.csrrs(deleg_address, 0) >> code) & 1) == 0 {
        PrivilegeMode::Machine
    } else {
        PrivilegeMode::Supervisor
    }
}

/// Picks the M-mode or S-mode variant of a trap CSR or status field.
/// Only M-mode and S-mode take traps or execute xRET.
fn select<T>(privilege_mode: &PrivilegeMode, m: T, s: T) -> T {
    match privilege_mode {
        PrivilegeMode::Machine => m,
        PrivilegeMode::Supervisor => s,
        PrivilegeMode::User => unreachable!("U-mode neither takes traps nor executes xRET"),
    }
}

/// A mask of the field's width, aligned to bit 0.
fn field_mask(field: &Range<usize>) -> u64 {
    (1 << (field.end - field.start)) - 1
}

fn read_status_field(
    csr: &mut ControlAndStatusRegister,
    address: u64,
    field: &Range<usize>,
) -> u64 {
    let status = csr.csrrs(address, 0);
    (status >> field.start) & field_mask(field)
}

fn update_status_field(
    csr: &mut ControlAndStatusRegister,
    address: u64,
    field: &Range<usize>,
    value: u64,
) {
    let mask = field_mask(field);
    csr.csrrc(address, mask << field.start);
    csr.csrrs(address, (value & mask) << field.start);
}

fn select_tval(cause: &Cause, faulting_address: u64, faulting_instruction: u32) -> u64 {
    if let Cause::Exception(exception) = cause {
        match exception {
            Exception::InstructionAddressMisaligned
            | Exception::LoadAddressMisaligned
            | Exception::StoreAddressMisaligned
            | Exception::Breakpoint
            | Exception::InstructionAccessFault
            | Exception::LoadAccessFault
            | Exception::StoreAccessFault
            | Exception::InstructionPageFault
            | Exception::LoadPageFault
            | Exception::StorePageFault => faulting_address,
            Exception::IllegalInstruction => faulting_instruction as u64,
            _ => 0,
        }
    } else {
        0
    }
}

fn handle_trap(
    cause: &Cause,
    pc_address: u64,
    instruction: u32,
    current_privilege_mode: PrivilegeMode,
    csr: &mut ControlAndStatusRegister,
) -> (PrivilegeMode, u64) {
    let next_privilege_mode = delegated_privilege_mode(csr, cause, current_privilege_mode);
    // set cause register
    let cause_address = select(&next_privilege_mode, MCAUSE, SCAUSE);
    csr.csrrw(cause_address, cause.to_primitive());

    // set exception program counter
    let epc_address = select(&next_privilege_mode, MEPC, SEPC);
    csr.csrrw(epc_address, pc_address);

    // set trap value register
    let tval_address = select(&next_privilege_mode, MTVAL, STVAL);
    let tval = select_tval(cause, pc_address, instruction);
    csr.csrrw(tval_address, tval);

    // set previous privilege
    let status_address = select(&next_privilege_mode, MSTATUS, SSTATUS);
    let pp_field = select(&next_privilege_mode, STATUS_MPP, STATUS_SPP);
    update_status_field(
        csr,
        status_address,
        &pp_field,
        current_privilege_mode as u64,
    );

    // set previous interrupt enable
    let ie_field = select(&next_privilege_mode, STATUS_MIE, STATUS_SIE);
    let ie = read_status_field(csr, status_address, &ie_field);
    let pie_field = select(&next_privilege_mode, STATUS_MPIE, STATUS_SPIE);
    update_status_field(csr, status_address, &pie_field, ie);

    // disable interrupt enable
    update_status_field(csr, status_address, &ie_field, 0);

    // set pc to trap-vector base-address register
    let tvec_address = select(&next_privilege_mode, MTVEC, STVEC);
    let tvec = csr.csrrs(tvec_address, 0);
    (next_privilege_mode, tvec)
}

fn handle_exception_return(
    exception_return: &ExceptionReturn,
    csr: &mut ControlAndStatusRegister,
) -> (PrivilegeMode, u64) {
    // Use the mode the xRET returns from rather than the current mode: sret
    // can also be executed in M-mode, and it still uses the S-mode fields.
    let current_privilege_mode = match exception_return {
        ExceptionReturn::Supervisor => PrivilegeMode::Supervisor,
        ExceptionReturn::Machine => PrivilegeMode::Machine,
    };
    let status_address = select(&current_privilege_mode, MSTATUS, SSTATUS);

    // restore interrupt enable
    let pie_field = select(&current_privilege_mode, STATUS_MPIE, STATUS_SPIE);
    let ie_field = select(&current_privilege_mode, STATUS_MIE, STATUS_SIE);
    let pie = read_status_field(csr, status_address, &pie_field);
    update_status_field(csr, status_address, &ie_field, pie);

    // set 1 to previous interrupt enable
    update_status_field(csr, status_address, &pie_field, 1);

    // read previous privilege
    let pp_field = select(&current_privilege_mode, STATUS_MPP, STATUS_SPP);
    let pp = PrivilegeMode::from_primitive(read_status_field(csr, status_address, &pp_field));

    // set U-mode to previous privilege
    update_status_field(csr, status_address, &pp_field, PrivilegeMode::User as u64);

    // read exception program counter
    let epc_address = select(&current_privilege_mode, MEPC, SEPC);
    let epc = csr.csrrs(epc_address, 0);

    (pp, epc)
}

pub fn handle_cause(
    cause: &Cause,
    pc_address: u64,
    instruction: u32,
    current_privilege_mode: PrivilegeMode,
    csr: &mut ControlAndStatusRegister,
) -> (PrivilegeMode, u64) {
    match cause {
        Cause::ExceptionReturn(exception_return) => handle_exception_return(exception_return, csr),
        _ => handle_trap(cause, pc_address, instruction, current_privilege_mode, csr),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIE: u64 = 1 << 3;
    const MPIE: u64 = 1 << 7;
    const MPP: u64 = 0b11 << 11;

    #[test]
    fn status_fields_are_read_and_updated_in_place() {
        let mut csr = ControlAndStatusRegister::default();
        csr.write(MSTATUS, MIE | (1 << 30));
        assert_eq!(read_status_field(&mut csr, MSTATUS, &STATUS_MIE), 1);
        update_status_field(&mut csr, MSTATUS, &STATUS_MPP, 0b01);
        assert_eq!(read_status_field(&mut csr, MSTATUS, &STATUS_MPP), 0b01);
        // Other bits are left as they were.
        assert_eq!(csr.read(MSTATUS), MIE | (1 << 30) | (0b01 << 11));
    }

    #[test]
    fn trap_to_machine_mode_and_return() {
        let mut csr = ControlAndStatusRegister::default();
        csr.write(MSTATUS, MIE);
        csr.write(MTVEC, 0x8000_0004);

        let cause = Cause::Exception(Exception::IllegalInstruction);
        let (prv, pc) = handle_cause(&cause, 0x8000_0100, 0, PrivilegeMode::Supervisor, &mut csr);
        assert!(prv == PrivilegeMode::Machine);
        assert_eq!(pc, 0x8000_0004);
        assert_eq!(csr.read(MEPC), 0x8000_0100);
        // MPP holds the previous mode, MPIE the previous MIE, and MIE is cleared.
        assert_eq!(csr.read(MSTATUS), MPIE | (0b01 << 11));

        let ret = Cause::ExceptionReturn(ExceptionReturn::Machine);
        let (prv, pc) = handle_cause(&ret, 0, 0, PrivilegeMode::Machine, &mut csr);
        assert!(prv == PrivilegeMode::Supervisor);
        assert_eq!(pc, 0x8000_0100);
        // MIE is restored from MPIE, MPIE is set, and MPP becomes U.
        assert_eq!(csr.read(MSTATUS) & (MIE | MPIE | MPP), MIE | MPIE);
    }

    #[test]
    fn delegated_trap_goes_to_supervisor_mode_and_returns() {
        const SIE: u64 = 1 << 1;
        const SPIE: u64 = 1 << 5;
        const SPP: u64 = 1 << 8;
        let mut csr = ControlAndStatusRegister::default();
        // Delegate environment calls from U-mode (exception code 8) to S-mode.
        csr.write(MEDELEG, 1 << 8);
        csr.write(STVEC, 0x8000_0200);
        csr.write(SSTATUS, SIE);

        let cause = Cause::Exception(Exception::EnvironmentCallFromUserMode);
        let (prv, pc) = handle_cause(&cause, 0x8000_0100, 0, PrivilegeMode::User, &mut csr);
        assert!(prv == PrivilegeMode::Supervisor);
        assert_eq!(pc, 0x8000_0200);
        assert_eq!(csr.read(SEPC), 0x8000_0100);
        assert_eq!(csr.read(SCAUSE), 8);
        // SPP holds U-mode (0), SPIE the previous SIE, and SIE is cleared.
        assert_eq!(csr.read(SSTATUS) & (SIE | SPIE | SPP), SPIE);

        let ret = Cause::ExceptionReturn(ExceptionReturn::Supervisor);
        let (prv, pc) = handle_cause(&ret, 0, 0, PrivilegeMode::Supervisor, &mut csr);
        assert!(prv == PrivilegeMode::User);
        assert_eq!(pc, 0x8000_0100);
        assert_eq!(csr.read(SSTATUS) & (SIE | SPIE | SPP), SIE | SPIE);
    }

    #[test]
    fn trap_in_machine_mode_is_not_delegated() {
        let mut csr = ControlAndStatusRegister::default();
        // Delegate illegal instruction exceptions (code 2) to S-mode.
        csr.write(MEDELEG, 1 << 2);
        csr.write(MTVEC, 0x8000_0004);
        csr.write(STVEC, 0x8000_0200);
        let cause = Cause::Exception(Exception::IllegalInstruction);

        let (prv, pc) = handle_cause(&cause, 0x8000_0100, 0, PrivilegeMode::Machine, &mut csr);
        assert!(prv == PrivilegeMode::Machine);
        assert_eq!(pc, 0x8000_0004);
        assert_eq!(csr.read(MEPC), 0x8000_0100);

        // The same exception in S-mode is delegated.
        let (prv, pc) = handle_cause(&cause, 0x8000_0100, 0, PrivilegeMode::Supervisor, &mut csr);
        assert!(prv == PrivilegeMode::Supervisor);
        assert_eq!(pc, 0x8000_0200);
    }

    #[test]
    fn sret_in_machine_mode_uses_supervisor_fields() {
        const SPP: u64 = 1 << 8;
        let mut csr = ControlAndStatusRegister::default();
        csr.write(SEPC, 0x8000_0300);
        csr.write(SSTATUS, SPP);
        csr.write(MEPC, 0x8000_0400);

        let ret = Cause::ExceptionReturn(ExceptionReturn::Supervisor);
        let (prv, pc) = handle_cause(&ret, 0, 0, PrivilegeMode::Machine, &mut csr);
        assert!(prv == PrivilegeMode::Supervisor);
        assert_eq!(pc, 0x8000_0300);
        assert_eq!(csr.read(SSTATUS) & SPP, 0);
    }
}
