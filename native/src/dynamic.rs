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

// Internal short-branch assembler. Labels are indices into a fixed table.
#[derive(Default)]
struct Branches {
    bytes: Vec<u8>,
    labels: [Option<usize>; 3],
    fixups: Vec<(usize, usize)>,
}
impl Branches {
    fn emit(&mut self, bytes: &[u8]) { self.bytes.extend_from_slice(bytes); }
    fn jump(&mut self, opcode: u8, label: usize) {
        self.bytes.push(opcode);
        self.fixups.push((self.bytes.len(), label));
        self.bytes.push(0);
    }
    fn bind(&mut self, label: usize) {
        assert!(self.labels[label].replace(self.bytes.len()).is_none());
    }
    fn finish(mut self) -> Result<Vec<u8>, &'static str> {
        for (pos,label) in self.fixups {
            let target = self.labels[label].ok_or("unbound label")?;
            let delta = target as i64 - (pos as i64 + 1);
            self.bytes[pos] = i8::try_from(delta).map_err(|_| "branch out of range")? as u8;
        }
        Ok(self.bytes)
    }
}
/// System V division: status 2 for zero divisor, 1 for overflow.
pub fn emit_div_system_v() -> Vec<u8> {
    let mut a = Branches::default();
    a.emit(&[0x49,0x89,0xd0,0x48,0x85,0xf6]);
    a.jump(0x74,0);
    a.emit(&[0x48,0x89,0xf8,0x48,0x83,0xfe,0xff]);
    a.jump(0x75,1);
    a.emit(&[0x49,0xb9,0,0,0,0,0,0,0,0x80,0x4c,0x39,0xc8]);
    a.jump(0x74,2);
    a.bind(1);
    a.emit(&[0x48,0x99,0x48,0xf7,0xfe,0x49,0x89,0x00,0x31,0xc0,0xc3]);
    a.bind(0);
    a.emit(&[0xb8,2,0,0,0,0xc3]);
    a.bind(2);
    a.emit(&[0xb8,1,0,0,0,0xc3]);
    a.finish().expect("fixed division template")
}
#[test]
fn invalid_fixups() {
    let mut a=Branches::default();
    a.jump(0x74,0);
    assert_eq!(a.finish(),Err("unbound label"));
    let mut a=Branches::default();
    a.jump(0x74,0);
    a.emit(&[0;128]);
    a.bind(0);
    assert_eq!(a.finish(),Err("branch out of range"));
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
