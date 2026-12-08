//! System V x86-64, up to two integer arguments, (out: *mut i64, a: i64, b: i64) -> u32.
//! Stack baseline for differential testing; register allocation not yet integrated.
use crate::ssa::{Program,Inst};
pub fn compile(p:&Program)->Result<Vec<u8>, &'static str> {
    p.verify()?;
    if p.arity>2 {return Err("unsupported arity");}
    let frame=(p.code.len()*8) as u32;
    let mut b=vec![0x48,0x81,0xec];
    b.extend(frame.to_le_bytes());
    let facts=crate::range::analyze(p)?;
    let mut fixups=Vec::new();
    let mut zero_fixups=Vec::new();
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
                if !facts[i].nontrapping {b.extend([0x0f,0x80]);fixups.push(b.len());b.extend([0;4]);}
            }
            Inst::Div(a,c) if matches!(p.code[c],Inst::Const(n) if n>0 && (n as u64).is_power_of_two())=>{
                let Inst::Const(n)=p.code[c] else {unreachable!()};
                slot(&mut b,&[0x48,0x8b,0x84,0x24],a);
                let k=n.trailing_zeros() as u8;
                if k!=0 {
                    // Bias negative dividends before arithmetic shift (round toward zero).
                    b.extend([0x48,0x89,0xc1,0x48,0xc1,0xf9,63,0x48,0xc1,0xe9,64-k,0x48,0x01,0xc8,0x48,0xc1,0xf8,k]);
                }
            }
            Inst::Div(a,c)=>{
                // RCX divisor; RDX is also the second input argument, preserve it.
                b.extend([0x49,0x89,0xd0]);
                slot(&mut b,&[0x48,0x8b,0x84,0x24],a);
                slot(&mut b,&[0x48,0x8b,0x8c,0x24],c);
                if !facts[i].nontrapping {
                b.extend([0x48,0x85,0xc9,0x0f,0x84]);zero_fixups.push(b.len());b.extend([0;4]);
                b.extend([0x48,0x83,0xf9,0xff,0x75,0x13,0x49,0xb9,0,0,0,0,0,0,0,0x80,0x4c,0x39,0xc8,0x0f,0x84]);
                fixups.push(b.len());b.extend([0;4]);
                }
                b.extend([0x48,0x99,0x48,0xf7,0xf9,0x4c,0x89,0xc2]);
            }
        }
        slot(&mut b,&[0x48,0x89,0x84,0x24],i);
    }
    slot(&mut b,&[0x48,0x8b,0x84,0x24],p.result);
    b.extend([0x48,0x89,0x07,0x31,0xc0,0x48,0x81,0xc4]);
    b.extend(frame.to_le_bytes());b.push(0xc3);
    let failure=b.len();
    b.extend([0xb8,1,0,0,0,0x48,0x81,0xc4]);b.extend(frame.to_le_bytes());b.push(0xc3);
    let zero=b.len();
    b.extend([0xb8,2,0,0,0,0x48,0x81,0xc4]);b.extend(frame.to_le_bytes());b.push(0xc3);
    for pos in zero_fixups { let d=i32::try_from(zero as i64-pos as i64-4).map_err(|_|"branch range")?; b[pos..pos+4].copy_from_slice(&d.to_le_bytes()); }
    for pos in fixups {
        let delta=i32::try_from(failure as i64-pos as i64-4).map_err(|_|"branch range")?;
        b[pos..pos+4].copy_from_slice(&delta.to_le_bytes());
    }
    Ok(b)
}
#[test]
fn lowering() {
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(2),Inst::Add(0,1)],result:2};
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

#[test]
fn proven_add_omits_overflow_branch(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(0),Inst::Add(0,1)],result:2};
    let b=compile(&p).unwrap();
    assert!(!b.windows(2).any(|w|w==[0x0f,0x80]));
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(1),Inst::Add(0,1)],result:2};
    assert!(compile(&p).unwrap().windows(2).any(|w|w==[0x0f,0x80]));
}

#[test]
fn proven_division_omits_zero_check(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(2),Inst::Div(0,1)],result:2};
    let b=compile(&p).unwrap();
    assert!(!b.windows(5).any(|w|w==[0x48,0x85,0xc9,0x0f,0x84]));
    let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),Inst::Div(0,1)],result:2};
    assert!(compile(&p).unwrap().windows(5).any(|w|w==[0x48,0x85,0xc9,0x0f,0x84]));
}
