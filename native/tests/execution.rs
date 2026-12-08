#![cfg(all(target_os="linux",target_arch="x86_64"))]
use vauil_native::{ssa::{Program,Inst},allocated,lower};
use std::{fs,io::Write,os::unix::fs::PermissionsExt,process::Command,sync::atomic::{AtomicUsize,Ordering}};
static NEXT:AtomicUsize=AtomicUsize::new(0);

fn execute(body:&[u8],a:i64,b:i64)->i32 {
    // Entry stub reserves output on stack, calls generated System V function,
    // exits with low byte of result or 200 + error status.
    let mut code=vec![0x48,0x83,0xec,0x10,0x48,0x89,0xe7,0x48,0xbe];
    code.extend(a.to_le_bytes());
    code.extend([0x48,0xba]);code.extend(b.to_le_bytes());
    code.push(0xe8);let call=code.len();code.extend([0;4]);
    code.extend([0x85,0xc0,0x75,0x05,0x8b,0x3c,0x24,0xeb,0x06,0x8d,0xb8,200,0,0,0,0xb8,60,0,0,0,0x0f,0x05]);
    let delta=(code.len()-call-4) as i32;
    code[call..call+4].copy_from_slice(&delta.to_le_bytes());
    code.extend(body);
    let mut elf=vauil_native::elf::exit_executable(0);
    elf.truncate(120);elf.extend(code);
    let len=(elf.len() as u64).to_le_bytes();
    elf[96..104].copy_from_slice(&len);elf[104..112].copy_from_slice(&len);
    let path=std::env::temp_dir().join(format!("vauil-exec-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
    f.write_all(&elf).unwrap();drop(f);
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    let result=Command::new(&path).status();
    fs::remove_file(&path).unwrap();
    result.unwrap().code().expect("generated process terminated by signal")
}
#[test]
fn differential_arithmetic() {
    for (op,a,b,expected) in [
        (Inst::Add(0,1),40,2,42),
        (Inst::Sub(0,1),44,2,42),
        (Inst::Mul(0,1),6,7,42),
        (Inst::Div(0,1),84,2,42),
        (Inst::Div(0,1),42,0,202),
        (Inst::Div(0,1),i64::MIN,-1,201),
        (Inst::Add(0,1),i64::MAX,1,201),
        (Inst::Sub(0,1),i64::MIN,1,201),
        (Inst::Mul(0,1),i64::MAX,2,201),
    ] {
        let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),op],result:2};
        assert_eq!(execute(&lower::compile(&p).unwrap(),a,b),expected);
        assert_eq!(execute(&allocated::compile(&p).unwrap(),a,b),expected);
    }
}
