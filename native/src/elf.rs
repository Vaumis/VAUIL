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

// Segmented ELF layout deliberately uses fixed addresses for this prototype.
// The public layout function lets a future linker resolve symbols before emission.
const SEGMENT_PAGE: usize = 4096;
const SEGMENT_BASE: u64 = 0x400000;
const SEGMENT_HEADER: usize = 64 + 4 * 56;
const SEGMENT_LIMIT: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentLayout {
    pub code: u64,
    pub rodata: u64,
    pub data: u64,
    pub bss: u64,
}

fn page_up(n: usize) -> usize {
    // All callers have already bounded their inputs.
    (n + SEGMENT_PAGE - 1) & !(SEGMENT_PAGE - 1)
}

/// File-backed RX, R and RW segments occupy distinct pages. BSS follows
/// initialized writable data and consumes memory, not file bytes.
pub fn segment_layout(code: usize, rodata: usize, data: usize, bss: usize)
    -> Result<SegmentLayout, &'static str>
{
    if code == 0 || code > SEGMENT_LIMIT || rodata > SEGMENT_LIMIT ||
        data > SEGMENT_LIMIT || bss > SEGMENT_LIMIT ||
        data + bss > SEGMENT_LIMIT {
        return Err("invalid segment size");
    }
    let ro = page_up(SEGMENT_HEADER + code);
    let rw = page_up(ro + rodata);
    Ok(SegmentLayout {
        code: SEGMENT_BASE + SEGMENT_HEADER as u64,
        rodata: SEGMENT_BASE + ro as u64,
        data: SEGMENT_BASE + rw as u64,
        bss: SEGMENT_BASE + (rw + data) as u64,
    })
}

/// Emit a standalone fixed-address ELF64 executable with separate RX, R, RW
/// mappings and an explicitly non-executable stack. No foreign-code sandbox.
/// The entry is the first byte of code; callers must resolve addresses first.
pub fn segmented_executable(code: &[u8], rodata: &[u8], data: &[u8], bss: usize)
    -> Result<Vec<u8>, &'static str>
{
    let layout = segment_layout(code.len(), rodata.len(), data.len(), bss)?;
    let ro = (layout.rodata - SEGMENT_BASE) as usize;
    let rw = (layout.data - SEGMENT_BASE) as usize;
    let mut out = vec![0u8; SEGMENT_HEADER];
    fn put(b: &mut [u8], off: usize, v: u64, n: usize) {
        b[off..off+n].copy_from_slice(&v.to_le_bytes()[..n]);
    }
    fn ph(b: &mut [u8], index: usize, kind: u64, flags: u64,
          offset: usize, filesz: usize, memsz: usize, align: u64) {
        let h = 64 + index * 56;
        put(b,h,kind,4);
        put(b,h+4,flags,4);
        put(b,h+8,offset as u64,8);
        if kind == 1 {
            put(b,h+16,SEGMENT_BASE + offset as u64,8);
            put(b,h+24,SEGMENT_BASE + offset as u64,8);
        }
        put(b,h+32,filesz as u64,8);
        put(b,h+40,memsz as u64,8);
        put(b,h+48,align,8);
    }
    out[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    put(&mut out,16,2,2);
    put(&mut out,18,62,2);
    put(&mut out,20,1,4);
    put(&mut out,24,layout.code,8);
    put(&mut out,32,64,8);
    put(&mut out,52,64,2);
    put(&mut out,54,56,2);
    put(&mut out,56,4,2);
    let rx_size = SEGMENT_HEADER + code.len();
    ph(&mut out,0,1,5,0,rx_size,rx_size,4096);
    if !rodata.is_empty() {
        ph(&mut out,1,1,4,ro,rodata.len(),rodata.len(),4096);
    }
    if !data.is_empty() || bss != 0 {
        ph(&mut out,2,1,6,rw,data.len(),data.len()+bss,4096);
    }
    ph(&mut out,3,0x6474e551,6,0,0,0,16);
    out.extend_from_slice(code);
    if !rodata.is_empty() {
        out.resize(ro,0);
        out.extend_from_slice(rodata);
    }
    if !data.is_empty() || bss != 0 {
        out.resize(rw,0);
        out.extend_from_slice(data);
    }
    Ok(out)
}

#[test]
fn segmented_layout_permissions() {
    let layout = segment_layout(1,1,1,8192).unwrap();
    let bytes = segmented_executable(&[0xc3], &[7], &[9], 8192).unwrap();
    assert_eq!(layout.code,0x400120);
    assert_eq!(layout.rodata,0x401000);
    assert_eq!(layout.data,0x402000);
    assert_eq!(layout.bss,0x402001);
    let read = |off:usize| u64::from_le_bytes(bytes[off..off+8].try_into().unwrap());
    assert_eq!(read(24), layout.code);
    for (index, flags) in [(0,5u32),(1,4),(2,6),(3,6)] {
        let h = 64 + index*56;
        assert_eq!(u32::from_le_bytes(bytes[h+4..h+8].try_into().unwrap()), flags);
        assert_ne!(flags&3,3); // never writable and executable
    }
    assert_eq!(read(64+2*56+32),1);
    assert_eq!(read(64+2*56+40),8193);
    assert_eq!(bytes.len(),8193);
    assert!(segment_layout(0,0,0,0).is_err());
    assert!(segment_layout(1,0,SEGMENT_LIMIT,1).is_err());
    assert!(segment_layout(usize::MAX,0,0,0).is_err());
}

#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
#[test]
fn execute_segmented_data() {
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    use std::{fs,io::Write,os::unix::fs::PermissionsExt,process::Command};
    // mov eax,[rip+ro]; add eax,[rip+data]; add eax,[rip+bss];
    // mov [rip+bss],eax; mov edi,[rip+bss]; mov eax,60; syscall.
    let mut code = vec![0x8b,0x05,0,0,0,0,0x03,0x05,0,0,0,0,
        0x03,0x05,0,0,0,0,0x89,0x05,0,0,0,0,0x8b,0x3d,0,0,0,0,
        0xb8,60,0,0,0,0x0f,0x05];
    let layout=segment_layout(code.len(),4,4,4).unwrap();
    for (offset,address) in [(2,layout.rodata),(8,layout.data),
        (14,layout.bss),(20,layout.bss),(26,layout.bss)] {
        let next=layout.code+(offset+4) as u64;
        let delta=i32::try_from(address as i64-next as i64).unwrap();
        code[offset..offset+4].copy_from_slice(&delta.to_le_bytes());
    }
    let image=segmented_executable(&code,&19i32.to_le_bytes(),&23i32.to_le_bytes(),4).unwrap();
    let path=std::env::temp_dir().join(format!("vauil-segments-{}",std::process::id()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
    f.write_all(&image).unwrap();
    drop(f);
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    let result=Command::new(&path).status();
    fs::remove_file(&path).unwrap();
    assert_eq!(result.unwrap().code(),Some(42));
}
