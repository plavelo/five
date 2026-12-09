#[derive(Copy, Clone, PartialEq, Default)]
pub enum PrivilegeMode {
    User = 0b00,
    Supervisor = 0b01,
    #[default]
    Machine = 0b11,
}

impl PrivilegeMode {
    pub fn from_primitive(mode: u64) -> Self {
        match mode {
            0 => Self::User,
            0b01 => Self::Supervisor,
            0b11 => Self::Machine,
            _ => panic!(),
        }
    }
}
