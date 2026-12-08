//! Experimental System V x86-64 ABI: (i64, i64, *mut i64) -> u32.
//! Caller supplies a valid writable output pointer. 0 success, 1 overflow.
//! No output write on failure. Not the Windows ABI.
pub enum Operation { Add, Sub, Mul }
pub fn emit_checked(op: Operation) -> Vec<u8> {
    let mut code = vec![0x48,0x89,0xf8]; // mov rax,rdi
    code.extend_from_slice(match op {
        Operation::Add => &[0x48,0x01,0xf0],
        Operation::Sub => &[0x48,0x29,0xf0],
        Operation::Mul => &[0x48,0x0f,0xaf,0xc6],
    });
    code.extend_from_slice(&[
        0x70,0x06, // jo failure
        0x48,0x89,0x02, // mov [rdx],rax
        0x31,0xc0,0xc3, // xor eax,eax; ret
        0xb8,1,0,0,0,0xc3 // failure: mov eax,1; ret
    ]);
    code
}
#[test]
fn encoding() {
    assert_eq!(emit_checked(Operation::Add),vec![0x48,0x89,0xf8,0x48,0x01,0xf0,0x70,6,0x48,0x89,2,0x31,0xc0,0xc3,0xb8,1,0,0,0,0xc3]);
    assert_eq!(emit_checked(Operation::Mul).len(),21);
}

/// Windows x64 ABI: RCX, RDX, R8. Same status contract as System V.
pub fn emit_checked_windows(op: Operation) -> Vec<u8> {
    let mut code = vec![0x48,0x89,0xc8];
    code.extend_from_slice(match op {
        Operation::Add => &[0x48,0x01,0xd0],
        Operation::Sub => &[0x48,0x29,0xd0],
        Operation::Mul => &[0x48,0x0f,0xaf,0xc2],
    });
    code.extend_from_slice(&[0x70,6,0x49,0x89,0x00,0x31,0xc0,0xc3,0xb8,1,0,0,0,0xc3]);
    code
}

/// System V division: status 2 for zero divisor, 1 for overflow.
/// Preserve output pointer in R8 because CQO/IDIV clobber RDX.
pub fn emit_div_system_v() -> Vec<u8> {
    vec![
        0x49,0x89,0xd0, // mov r8,rdx
        0x48,0x85,0xf6, // test rsi,rsi
        0x74,0x23, // jz zero (offset 43)
        0x48,0x89,0xf8, // mov rax,rdi
        0x48,0x83,0xfe,0xff, // cmp rsi,-1
        0x75,0x0f, // jne divide (offset 32)
        0x49,0xb9,0,0,0,0,0,0,0,0x80, // mov r9,MIN
        0x4c,0x39,0xc8, // cmp rax,r9
        0x74,0x11, // je overflow (offset 49)
        0x48,0x99, // cqo
        0x48,0xf7,0xfe, // idiv rsi
        0x49,0x89,0x00, // mov [r8],rax
        0x31,0xc0,0xc3, // success
        0xb8,2,0,0,0,0xc3, // zero
        0xb8,1,0,0,0,0xc3, // overflow
    ]
}
#[test]
fn windows_encoding() {
    assert_eq!(emit_checked_windows(Operation::Add),vec![0x48,0x89,0xc8,0x48,0x01,0xd0,0x70,6,0x49,0x89,0,0x31,0xc0,0xc3,0xb8,1,0,0,0,0xc3]);
}
#[test]
fn division_branch_targets() {
    let b=emit_div_system_v();
    assert_eq!(b.len(),55);
    assert_eq!(b[8+b[7] as usize],0xb8);
    assert_eq!(&b[17+b[16] as usize..19+b[16] as usize], &[0x48,0x99]);
    assert_eq!(b[32+b[31] as usize],0xb8);
}
