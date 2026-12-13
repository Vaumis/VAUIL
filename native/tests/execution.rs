#![cfg(all(target_os="linux",target_arch="x86_64"))]
use vauil_native::{ssa::{Program,Inst},allocated,lower};
use std::{fs,io::Write,os::unix::fs::PermissionsExt,process::Command,sync::atomic::{AtomicUsize,Ordering}};
static EXEC_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());
static NEXT:AtomicUsize=AtomicUsize::new(0);

fn execute(body:&[u8],a:i64,b:i64)->(i32,Vec<u8>) {
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    // Entry stub reserves output on stack, calls generated System V function,
    // writes all eight result bytes on success; exits with status on error.
    let mut code=vec![0x48,0x83,0xec,0x10,0x48,0x89,0xe7,0x48,0xbe];
    code.extend(a.to_le_bytes());
    code.extend([0x48,0xba]);code.extend(b.to_le_bytes());
    code.push(0xe8);let call=code.len();code.extend([0;4]);
    code.extend([0x85,0xc0,0x75,0]);
    let error_branch=code.len()-1;
    code.extend([
        0xb8,1,0,0,0,0xbf,1,0,0,0,0x48,0x89,0xe6,0xba,8,0,0,0,0x0f,0x05,
        0x31,0xff,0xb8,60,0,0,0,0x0f,0x05]);
    code[error_branch]=u8::try_from(code.len()-error_branch-1).unwrap();
    code.extend([0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05]);
    let delta=(code.len()-call-4) as i32;
    code[call..call+4].copy_from_slice(&delta.to_le_bytes());
    code.extend(body);
    let elf=vauil_native::elf::executable(&code).unwrap();
    let path=std::env::temp_dir().join(format!("vauil-exec-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
    f.write_all(&elf).unwrap();drop(f);
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    let result=Command::new(&path).output();
    fs::remove_file(&path).unwrap();
    let result=result.unwrap();
    (result.status.code().expect("generated process terminated by signal"),result.stdout)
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
        let want=if expected>=200 {(expected-200,vec![])}else{(0,(expected as i64).to_le_bytes().to_vec())};
        assert_eq!(execute(&lower::compile(&p).unwrap(),a,b),want);
        assert_eq!(execute(&allocated::compile(&p).unwrap(),a,b),want);
    }
}

#[test]
fn full_width_results() {
    for (a,b) in [(i64::MAX,0),(i64::MIN,0),(-1000,1),(1<<40,1<<41)] {
        let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),Inst::Add(0,1)],result:2};
        let want=(0,p.evaluate(&[a,b]).unwrap().to_le_bytes().to_vec());
        assert_eq!(execute(&lower::compile(&p).unwrap(),a,b),want);
        assert_eq!(execute(&allocated::compile(&p).unwrap(),a,b),want);
    }
}

#[test]
fn power_of_two_division(){
    for d in [1,2,4,256,1i64<<62]{
        let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(d),Inst::Div(0,1)],result:2};
        for a in [i64::MIN,i64::MAX,-257,-3,-1,0,1,3,257]{
            let want=(0,p.evaluate(&[a]).unwrap().to_le_bytes().to_vec());
            assert_eq!(execute(&lower::compile(&p).unwrap(),a,0),want);
            assert_eq!(execute(&allocated::compile(&p).unwrap(),a,0),want);
        }
    }
}
