use crate::{
    emulator::cpu::csr::{ControlAndStatusRegister, Csr},
    isa::{
        csr::{machine_level::*, status::*, supervisor_level::*, user_level::*},
        privileged::{
            cause::{Cause, Exception},
            mode::PrivilegeMode,
        },
    },
};
use std::ops::Range;

fn delegated_privilege_mode(csr: &mut ControlAndStatusRegister, cause: &Cause) -> PrivilegeMode {
    let m_addr = if cause.is_interrupt() {
        MIDELEG
    } else {
        MEDELEG
    };
    let s_addr = if cause.is_interrupt() {
        SIDELEG
    } else {
        SEDELEG
    };
    let code = cause.exception_code();
    if ((csr.csrrs(m_addr, 0) >> code) & 1) == 0 {
        PrivilegeMode::Machine
    } else if ((csr.csrrs(s_addr, 0) >> code) & 1) == 0 {
        PrivilegeMode::Supervisor
    } else {
        PrivilegeMode::User
    }
}

fn select_address(
    privilege_mode: &PrivilegeMode,
    m_address: u64,
    s_address: u64,
    u_address: u64,
) -> u64 {
    match privilege_mode {
        PrivilegeMode::Machine => m_address,
        PrivilegeMode::Supervisor => s_address,
        PrivilegeMode::User => u_address,
    }
}

fn select_status_field(
    privilege_mode: &PrivilegeMode,
    m_field: Range<usize>,
    s_field: Range<usize>,
    u_field: Range<usize>,
) -> Range<usize> {
    match privilege_mode {
        PrivilegeMode::Machine => m_field,
        PrivilegeMode::Supervisor => s_field,
        PrivilegeMode::User => u_field,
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
    let next_privilege_mode = delegated_privilege_mode(csr, cause);
    // set cause register
    let cause_address = select_address(&next_privilege_mode, MCAUSE, SCAUSE, UCAUSE);
    csr.csrrw(cause_address, cause.to_primitive());

    // set exception program counter
    let epc_address = select_address(&next_privilege_mode, MEPC, SEPC, UEPC);
    csr.csrrw(epc_address, pc_address);

    // set trap value register
    let tval_address = select_address(&next_privilege_mode, MTVAL, STVAL, UTVAL);
    let tval = select_tval(cause, pc_address, instruction);
    csr.csrrw(tval_address, tval);

    // set previous privilege
    let status_address = select_address(&next_privilege_mode, MSTATUS, SSTATUS, USTATUS);
    match next_privilege_mode {
        PrivilegeMode::Machine => update_status_field(
            csr,
            status_address,
            &STATUS_MPP,
            current_privilege_mode as u64,
        ),
        PrivilegeMode::Supervisor => update_status_field(
            csr,
            status_address,
            &STATUS_SPP,
            current_privilege_mode as u64,
        ),
        PrivilegeMode::User => {}
    }

    // set previous interrupt enable
    let ie_field = select_status_field(&next_privilege_mode, STATUS_MIE, STATUS_SIE, STATUS_UIE);
    let ie = read_status_field(csr, status_address, &ie_field);
    let pie_field =
        select_status_field(&next_privilege_mode, STATUS_MPIE, STATUS_SPIE, STATUS_UPIE);
    update_status_field(csr, status_address, &pie_field, ie);

    // disable interrupt enable
    update_status_field(csr, status_address, &ie_field, 0);

    // set pc to trap-vector base-address register
    let tvec_address = select_address(&next_privilege_mode, MTVEC, STVEC, UTVEC);
    let tvec = csr.csrrs(tvec_address, 0);
    (next_privilege_mode, tvec)
}

fn handle_exception_return(
    current_privilege_mode: PrivilegeMode,
    csr: &mut ControlAndStatusRegister,
) -> (PrivilegeMode, u64) {
    let status_address = select_address(&current_privilege_mode, MSTATUS, SSTATUS, USTATUS);

    // restore interrupt enable
    let pie_field = select_status_field(
        &current_privilege_mode,
        STATUS_MPIE,
        STATUS_SPIE,
        STATUS_UPIE,
    );
    let ie_field = select_status_field(&current_privilege_mode, STATUS_MIE, STATUS_SIE, STATUS_UIE);
    let pie = read_status_field(csr, status_address, &pie_field);
    update_status_field(csr, status_address, &ie_field, pie);

    // set 1 to previous interrupt enable
    update_status_field(csr, status_address, &pie_field, 1);

    // read previous privilege
    let pp = match current_privilege_mode {
        PrivilegeMode::Machine => {
            PrivilegeMode::from_primitive(read_status_field(csr, status_address, &STATUS_MPP))
        }
        PrivilegeMode::Supervisor => {
            PrivilegeMode::from_primitive(read_status_field(csr, status_address, &STATUS_SPP))
        }
        PrivilegeMode::User => PrivilegeMode::User,
    };

    // set 0 to previous privilege
    match current_privilege_mode {
        PrivilegeMode::Machine => update_status_field(csr, status_address, &STATUS_MPP, 0),
        PrivilegeMode::Supervisor => update_status_field(csr, status_address, &STATUS_SPP, 0),
        PrivilegeMode::User => {}
    };

    // read exception program counter
    let epc_address = select_address(&current_privilege_mode, MEPC, SEPC, UEPC);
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
        Cause::ExceptionReturn(_) => handle_exception_return(current_privilege_mode, csr),
        _ => handle_trap(cause, pc_address, instruction, current_privilege_mode, csr),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::isa::privileged::cause::ExceptionReturn;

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
}
