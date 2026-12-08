//! Experimental native lowering for checked integer constants.
#[derive(Debug, PartialEq, Eq)]
pub enum Error { Overflow, DivisionByZero }

pub fn checked_add(a: i64, b: i64) -> Result<i64, Error> {
    a.checked_add(b).ok_or(Error::Overflow)
}
pub fn checked_div(a: i64, b: i64) -> Result<i64, Error> {
    if b == 0 { return Err(Error::DivisionByZero); }
    a.checked_div(b).ok_or(Error::Overflow)
}

/// x86-64 function body: mov rax, imm64; ret.
/// Returns raw machine code, not an executable or a loader.
pub fn emit_i64_x86_64(value: i64) -> [u8; 11] {
    let mut bytes = [0u8; 11];
    bytes[0] = 0x48;
    bytes[1] = 0xb8;
    bytes[2..10].copy_from_slice(&value.to_le_bytes());
    bytes[10] = 0xc3;
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encoding() {
        assert_eq!(emit_i64_x86_64(42), [0x48,0xb8,42,0,0,0,0,0,0,0,0xc3]);
        assert_eq!(&emit_i64_x86_64(-1)[2..10], &[255;8]);
    }
    #[test]
    fn arithmetic() {
        assert_eq!(checked_add(i64::MAX,1),Err(Error::Overflow));
        assert_eq!(checked_div(i64::MIN,-1),Err(Error::Overflow));
        assert_eq!(checked_div(1,0),Err(Error::DivisionByZero));
        assert_eq!(checked_div(-7,3),Ok(-2));
    }
}
