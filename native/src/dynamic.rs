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
