//! System V x86-64, up to two integer arguments, (out: *mut i64, a: i64, b: i64) -> u32.
//! Stack baseline for differential testing; register allocation not yet integrated.
use crate::ssa::{Program,Inst};
pub fn compile(p:&Program)->Result<Vec<u8>, &'static str> {
    p.verify()?;
    if p.arity>2 {return Err("unsupported arity");}
    let frame=(p.code.len()*8) as u32;
    let mut b=vec![0x48,0x81,0xec];
    b.extend(frame.to_le_bytes());
    let mut fixups=Vec::new();
    // ABI: output pointer RDI, input arguments RSI and RDX.

    fn slot(b:&mut Vec<u8>, op:&[u8], i:usize) {
        b.extend_from_slice(op);
        b.extend(((i*8) as u32).to_le_bytes());
    }
    for (i,op) in p.code.iter().enumerate() {
        match *op {
            Inst::Const(v)=>{b.extend([0x48,0xb8]);b.extend(v.to_le_bytes());}
            Inst::Arg(a)=>{b.extend(match a {0=>[0x48,0x89,0xf0],1=>[0x48,0x89,0xd0],_=>return Err("unsupported argument")});}
            Inst::Add(a,c)|Inst::Sub(a,c)|Inst::Mul(a,c)=>{
                slot(&mut b,&[0x48,0x8b,0x84,0x24],a);
                match *op {
                    Inst::Add(..)=>slot(&mut b,&[0x48,0x03,0x84,0x24],c),
                    Inst::Sub(..)=>slot(&mut b,&[0x48,0x2b,0x84,0x24],c),
                    _=>slot(&mut b,&[0x48,0x0f,0xaf,0x84,0x24],c),
                }
                b.extend([0x0f,0x80]);fixups.push(b.len());b.extend([0;4]);
            }
            _=>return Err("unsupported instruction"),
        }
        slot(&mut b,&[0x48,0x89,0x84,0x24],i);
    }
    slot(&mut b,&[0x48,0x8b,0x84,0x24],p.result);
    b.extend([0x48,0x89,0x07,0x31,0xc0,0x48,0x81,0xc4]);
    b.extend(frame.to_le_bytes());b.push(0xc3);
    let failure=b.len();
    b.extend([0xb8,1,0,0,0,0x48,0x81,0xc4]);b.extend(frame.to_le_bytes());b.push(0xc3);
    for pos in fixups {
        let delta=i32::try_from(failure as i64-pos as i64-4).map_err(|_|"branch range")?;
        b[pos..pos+4].copy_from_slice(&delta.to_le_bytes());
    }
    Ok(b)
}
#[test]
fn lowering() {
    let p=Program{arity:0,code:vec![Inst::Const(40),Inst::Const(2),Inst::Add(0,1)],result:2};
    let b=compile(&p).unwrap();
    assert_eq!(&b[..7], &[0x48,0x81,0xec,24,0,0,0]);
    let pos=b.windows(2).position(|w|w==[0x0f,0x80]).unwrap()+2;
    let delta=i32::from_le_bytes(b[pos..pos+4].try_into().unwrap());
    assert_eq!(&b[(pos as i32+4+delta) as usize..][..5], &[0xb8,1,0,0,0]);
}

#[test]
fn argument_lowering() {
    let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),Inst::Add(0,1)],result:2};
    let b=compile(&p).unwrap();
    assert_eq!(&b[7..10], &[0x48,0x89,0xf0]);
    assert_eq!(&b[18..21], &[0x48,0x89,0xd0]);
    assert_eq!(p.evaluate(&[40,2]),Ok(42));
}
