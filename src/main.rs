use std::env;
use std::fs;
use std::rc::Rc;

use cabbage::{ObjType, Parser, VM};

const YOUNG_LIMIT: usize = 1024;
const OLD_LIMIT: usize = 1024;
const PROMOTION_THRESHOLD: u8 = 2;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <file.asm>", args[0]);
        std::process::exit(1);
    }

    let source = match fs::read_to_string(&args[1]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error reading file '{}': {}", args[1], e);
            std::process::exit(1);
        }
    };

    let mut parser = Parser::new();
    let result = match parser.parse(&source) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Parse error: {}", e);
            std::process::exit(1);
        }
    };

    println!("=== Bytecode ({} bytes) ===", result.bytecode.len());
    for (i, byte) in result.bytecode.iter().enumerate() {
        print!("{:02X} ", byte);
        if (i + 1) % 16 == 0 {
            println!();
        }
    }
    println!("\n");

    println!("=== Constants ({}) ===", result.constants.len());
    for (i, constant) in result.constants.iter().enumerate() {
        println!("  [{}] \"{}\"", i, constant);
    }
    println!();

    let const_pool: Vec<ObjType> = result
        .constants
        .into_iter()
        .map(|s| ObjType::Str(Rc::new(s)))
        .collect();

    println!("=== Running VM ===");
    let mut vm = VM::new(
        result.bytecode,
        const_pool,
        YOUNG_LIMIT,
        OLD_LIMIT,
        PROMOTION_THRESHOLD,
    );
    if let Err(e) = vm.run() {
        eprintln!("VM error: {}", e);
        std::process::exit(1);
    }
}
