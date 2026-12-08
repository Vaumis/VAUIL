//! Minimal Linux x86-64 ELF64 executable, no libc or external linker.
pub fn exit_executable(status: u8) -> Vec<u8> {
    let code = [0xbf, status, 0, 0, 0, 0xb8, 60, 0, 0, 0, 0x0f, 0x05];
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
    b.extend_from_slice(&code);
    b
}

#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
#[test]
fn execute_generated_elf() {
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
