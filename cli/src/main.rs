use clap::{Parser, ValueEnum};
use five::{
    emulator::{
        Emulator,
        cpu::{Cpu, csr::Csr, xlen::Xlen},
    },
    isa::csr::user_level::CYCLE,
};
use std::fs::File;
use std::io::Result;

#[derive(Clone, Copy, ValueEnum)]
enum XlenArg {
    #[value(name = "32")]
    X32,
    #[value(name = "64")]
    X64,
}

#[derive(Parser)]
struct Opts {
    #[clap(short, long, default_value_t = 0)]
    timeout: u64,
    #[clap(short, long, action)]
    debug: bool,
    /// Register width in bits.
    #[clap(short, long, value_enum, default_value_t = XlenArg::X64)]
    xlen: XlenArg,
    input: String,
}

fn main() -> Result<()> {
    let opts = Opts::parse();
    let input = opts.input;
    let file = File::open(&input)?;
    let xlen = match opts.xlen {
        XlenArg::X32 => Xlen::X32,
        XlenArg::X64 => Xlen::X64,
    };
    let mut emulator = Emulator::new(xlen);
    emulator.load(file)?;
    let terminator = Some(|cpu: &Cpu| {
        if opts.timeout > 0 && cpu.csr.read(CYCLE) > opts.timeout {
            println!("timeout");
            return Some(0);
        }
        let value = cpu.bus.load64(0x80001000);
        if value == 1 { Some(1) } else { None }
    });
    let result = emulator.run(opts.debug, terminator);
    if result == 1 {
        println!("PASS: {}", input);
    } else {
        println!("FAIL({}): {}", result, input);
    }
    Ok(())
}
