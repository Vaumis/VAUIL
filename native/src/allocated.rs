//! System V x86-64, output RDI, arguments RSI/RDX.
//! Abstract registers map to R8-R11; RAX is scratch.
use crate::{ssa::{Program,Inst},regalloc::{allocate,Location}};
pub fn compile(p:&Program)->Result<Vec<u8>, &'static str> {
    if p.arity>2 {return Err("unsupported arity");}
    let a=allocate(p,4)?;
    let save_arg=p.arity==2 && p.code.iter().any(|op|matches!(op,Inst::Div(..)));
    let frame=((a.spill_slots+usize::from(save_arg))*8) as u32;
    let mut b=Vec::new();
    if frame!=0 {b.extend([0x48,0x81,0xec]);b.extend(frame.to_le_bytes());}
    if save_arg {b.extend([0x48,0x89,0x94,0x24]);b.extend((frame-8).to_le_bytes());}
    let facts=crate::range::analyze(p)?;
    let mut fixups=Vec::new();
    let mut zero_fixups=Vec::new();
    fn transfer(b:&mut Vec<u8>,l:Location,store:bool) {
        match l {
            Location::Register(r)=>b.extend([if store {0x49}else{0x4c},0x89,if store {0xc0+r as u8}else{0xc0+(r as u8)*8}]),
            Location::Spill(s)=>{b.extend([0x48,if store {0x89}else{0x8b},0x84,0x24]);b.extend(((s*8) as u32).to_le_bytes());}
        }
    }
    for (i,op) in p.code.iter().enumerate() {
        match *op {
            Inst::Const(v)=>{b.extend([0x48,0xb8]);b.extend(v.to_le_bytes());}
            Inst::Arg(n)=>match n {0=>b.extend([0x48,0x89,0xf0]),1=>{if save_arg {b.extend([0x48,0x8b,0x84,0x24]);b.extend((frame-8).to_le_bytes());}else{b.extend([0x48,0x89,0xd0]);}},_=>return Err("argument")},
            Inst::Add(x,y)|Inst::Sub(x,y)|Inst::Mul(x,y)=>{
                transfer(&mut b,a.locations[x],false);
                match a.locations[y] {
                    Location::Register(r)=>match *op {
                        Inst::Add(..)=>b.extend([0x4c,0x01,0xc0+8*r as u8]),
                        Inst::Sub(..)=>b.extend([0x4c,0x29,0xc0+8*r as u8]),
                        _=>b.extend([0x49,0x0f,0xaf,0xc0+r as u8]),
                    },
                    Location::Spill(s)=>{match *op { Inst::Add(..)=>b.extend([0x48,0x03,0x84,0x24]), Inst::Sub(..)=>b.extend([0x48,0x2b,0x84,0x24]), _=>b.extend([0x48,0x0f,0xaf,0x84,0x24]) };b.extend(((s*8) as u32).to_le_bytes());}
                }
                if !facts[i].nontrapping {b.extend([0x0f,0x80]);fixups.push(b.len());b.extend([0;4]);}
            }
            Inst::Div(x,y) if matches!(p.code[y],Inst::Const(n) if n>0 && (n as u64).is_power_of_two())=>{
                let Inst::Const(n)=p.code[y] else {unreachable!()};
                transfer(&mut b,a.locations[x],false);
                let k=n.trailing_zeros() as u8;
                if k!=0 {
                    // Bias negative dividends before arithmetic shift (round toward zero).
                    b.extend([0x48,0x89,0xc1,0x48,0xc1,0xf9,63,0x48,0xc1,0xe9,64-k,0x48,0x01,0xc8,0x48,0xc1,0xf8,k]);
                }
            }
            Inst::Div(x,y)=>{
                // Incoming RDX is saved in the frame; RCX holds divisor.
                transfer(&mut b,a.locations[y],false);
                b.extend([0x48,0x89,0xc1]);
                transfer(&mut b,a.locations[x],false);
                if !facts[i].nontrapping {
                b.extend([0x48,0x85,0xc9,0x0f,0x84]);zero_fixups.push(b.len());b.extend([0;4]);
                // Compare dividend with MIN using a rotate-free immediate test:
                // MIN / -1 is the only signed division overflow.
                b.extend([0x48,0x83,0xf9,0xff,0x75,0x13,0x48,0xba,0,0,0,0,0,0,0,0x80,0x48,0x39,0xd0,0x0f,0x84]);
                fixups.push(b.len());b.extend([0;4]);
                }
                b.extend([0x48,0x99,0x48,0xf7,0xf9]);
            }
        }
        transfer(&mut b,a.locations[i],true);
    }
    transfer(&mut b,a.locations[p.result],false);
    b.extend([0x48,0x89,0x07,0x31,0xc0]);
    fn finish(b:&mut Vec<u8>,frame:u32){if frame!=0{b.extend([0x48,0x81,0xc4]);b.extend(frame.to_le_bytes());}b.push(0xc3);}
    finish(&mut b,frame);
    let fail=b.len();
    b.extend([0xb8,1,0,0,0]);finish(&mut b,frame);
    let zero=b.len(); b.extend([0xb8,2,0,0,0]);finish(&mut b,frame);
    for pos in zero_fixups {let d=i32::try_from(zero as i64-pos as i64-4).map_err(|_|"branch range")?;b[pos..pos+4].copy_from_slice(&d.to_le_bytes());}
    for pos in fixups {let d=i32::try_from(fail as i64-pos as i64-4).map_err(|_|"branch range")?;b[pos..pos+4].copy_from_slice(&d.to_le_bytes());}
    Ok(b)
}
#[test]
fn register_path() {
    let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),Inst::Add(0,1)],result:2};
    let b=compile(&p).unwrap();
    assert_eq!(&b[..3], &[0x48,0x89,0xf0]);
    assert!(!b.is_empty());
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
