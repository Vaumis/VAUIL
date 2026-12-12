//! Minimal Linux x86-64 ELF64 executable, no libc or external linker.
pub fn exit_executable(status: u8) -> Vec<u8> {
    let code = [0xbf, status, 0, 0, 0, 0xb8, 60, 0, 0, 0, 0x0f, 0x05];
    executable(&code).expect("fixed exit code")
}

pub fn executable(code:&[u8])->Result<Vec<u8>,&'static str>{
    if code.is_empty() || code.len()>2*1024*1024{return Err("invalid code size");}
    let mut b = vec![0u8; 120];
    fn put(b: &mut [u8], off: usize, v: u64, n: usize) {
        b[off..off+n].copy_from_slice(&v.to_le_bytes()[..n]);
    }
    b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    put(&mut b,16,2,2); put(&mut b,18,62,2); put(&mut b,20,1,4);
    put(&mut b,24,0x400078,8); put(&mut b,32,64,8);
    put(&mut b,52,64,2); put(&mut b,54,56,2); put(&mut b,56,1,2);
    put(&mut b,64,1,4); put(&mut b,68,5,4);
    put(&mut b,80,0x400000,8); put(&mut b,88,0x400000,8);
    let size = (120+code.len()) as u64;
    put(&mut b,96,size,8); put(&mut b,104,size,8); put(&mut b,112,4096,8);
    b.extend_from_slice(code);
    Ok(b)
}

#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
static EXEC_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());

#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
#[test]
fn execute_generated_elf() {
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};
    let p = std::env::temp_dir().join(format!("vauil-elf-{}",std::process::id()));
    let mut opts = fs::OpenOptions::new();
    use std::io::Write;
    let mut f = opts.write(true).create_new(true).open(&p).unwrap();
    f.write_all(&exit_executable(42)).unwrap();
    drop(f);
    fs::set_permissions(&p,fs::Permissions::from_mode(0o700)).unwrap();
    let result = Command::new(&p).status();
    fs::remove_file(&p).unwrap();
    assert_eq!(result.unwrap().code(),Some(42));
}

#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
#[test]
fn execute_linked_call(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    use std::{fs,io::Write,os::unix::fs::PermissionsExt,process::Command};
    let stub=crate::abi::emit_constant_call("fixture",&[19,23]).unwrap();
    // mov rax,rdi; add rax,rsi; ret
    let linked=crate::abi::link_body(&stub,&[0x48,0x89,0xf8,0x48,0x01,0xf0,0xc3],0x400078+14).unwrap();
    // call wrapper at offset 14; exit with returned value.
    let mut code=vec![0xe8,9,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    code.extend(linked);
    let p=std::env::temp_dir().join(format!("vauil-linked-{}",std::process::id()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&p).unwrap();
    f.write_all(&executable(&code).unwrap()).unwrap();
    drop(f);
    fs::set_permissions(&p,fs::Permissions::from_mode(0o700)).unwrap();
    let result=Command::new(&p).status();
    fs::remove_file(&p).unwrap();
    assert_eq!(result.unwrap().code(),Some(42));
}
