//! Initial scalar C ABI planning; no symbol resolution or execution.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ArgLocation { Register(&'static str), Stack(usize) }
#[derive(Debug,PartialEq,Eq)]
pub struct CallLayout { pub args:Vec<ArgLocation>, pub stack_bytes:usize, pub padding:usize }
pub fn plan_sysv(arity:usize, rsp_mod16:usize)->Result<CallLayout,&'static str>{
    if arity>16 || !matches!(rsp_mod16,0|8){return Err("unsupported call layout");}
    let regs=["rdi","rsi","rdx","rcx","r8","r9"];
    let args=(0..arity).map(|i|if i<6{ArgLocation::Register(regs[i])}else{ArgLocation::Stack((i-6)*8)}).collect();
    let stack_bytes=arity.saturating_sub(6)*8;
    let padding=(rsp_mod16+16-stack_bytes%16)%16;
    Ok(CallLayout{args,stack_bytes,padding})
}
pub fn validate_symbol(name:&str)->Result<(),&'static str>{
    let mut b=name.bytes();
    if !b.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_') || name.len()>128 || !b.all(|c|c.is_ascii_alphanumeric()||c==b'_'){return Err("invalid external symbol");}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn layout(){
        for n in 0..=16 {for rsp in [0,8]{
            let p=plan_sysv(n,rsp).unwrap();
            assert_eq!((rsp+32-p.stack_bytes%16-p.padding)%16,0);
            assert_eq!(p.args.len(),n);
        }}
        assert_eq!(plan_sysv(7,8).unwrap().args[6],ArgLocation::Stack(0));
        assert!(plan_sysv(17,0).is_err());
    }
    #[test] fn symbols(){assert!(validate_symbol("sqlite3_open").is_ok());assert!(validate_symbol("bad/name").is_err());assert!(validate_symbol("").is_err());}
}

/// Leaf wrapper returning the external i64 result in RAX.
/// The caller/linker must resolve the rel32 displacement at relocation_offset.
pub struct CallStub { pub code:Vec<u8>, pub relocation_offset:usize, pub symbol:String }
pub fn emit_constant_call(symbol:&str,args:&[i64])->Result<CallStub,&'static str>{
    validate_symbol(symbol)?;
    let layout=plan_sysv(args.len(),8)?;
    let frame=layout.stack_bytes+layout.padding;
    let mut code=vec![0x48,0x81,0xec];
    code.extend((frame as u32).to_le_bytes());
    let regs=[[0x48,0xbf],[0x48,0xbe],[0x48,0xba],[0x48,0xb9],[0x49,0xb8],[0x49,0xb9]];
    for (i,v) in args.iter().enumerate(){
        if i<6 {code.extend(regs[i]);code.extend(v.to_le_bytes());}
        else {
            code.extend([0x48,0xb8]);code.extend(v.to_le_bytes());
            code.extend([0x48,0x89,0x84,0x24]);
            code.extend((((i-6)*8) as u32).to_le_bytes());
        }
    }
    code.push(0xe8);
    let relocation_offset=code.len();
    code.extend([0;4]);
    code.extend([0x48,0x81,0xc4]);code.extend((frame as u32).to_le_bytes());code.push(0xc3);
    Ok(CallStub{code,relocation_offset,symbol:symbol.into()})
}
#[test]
fn constant_call_layout(){
    for n in 0..=16 {
        let s=emit_constant_call("fixture",&vec![42;n]).unwrap();
        assert_eq!(s.code[s.relocation_offset-1],0xe8);
        assert_eq!(&s.code[s.relocation_offset..s.relocation_offset+4],&[0;4]);
        assert_eq!(s.code.last(),Some(&0xc3));
        let frame=u32::from_le_bytes(s.code[3..7].try_into().unwrap());
        assert_eq!(frame%16,8);
    }
    assert!(emit_constant_call("bad/name",&[]).is_err());
}

/// Resolve a call against an explicitly supplied symbol address.
/// Addresses refer to the final mapped image, not host pointers.
pub fn resolve_call(stub:&CallStub,base:u64,symbols:&std::collections::BTreeMap<String,u64>)->Result<Vec<u8>,&'static str>{
    let off=stub.relocation_offset;
    let end=off.checked_add(4).ok_or("invalid relocation")?;
    if off==0 || end>stub.code.len() || stub.code[off-1]!=0xe8 || stub.code[off..end]!=[0;4]{return Err("invalid relocation");}
    let target=*symbols.get(&stub.symbol).ok_or("unresolved symbol")?;
    let next=base.checked_add(u64::try_from(end).map_err(|_|"address overflow")?).ok_or("address overflow")?;
    let delta=i32::try_from(i128::from(target)-i128::from(next)).map_err(|_|"relocation out of range")?;
    let mut code=stub.code.clone();
    code[off..end].copy_from_slice(&delta.to_le_bytes());
    Ok(code)
}
#[test]
fn relocation_boundaries(){
    use std::collections::BTreeMap;
    let s=emit_constant_call("fixture",&[1,2]).unwrap();
    let base=0x1_0000_0000u64;
    let next=base+(s.relocation_offset+4) as u64;
    let mut symbols=BTreeMap::new();
    assert!(resolve_call(&s,base,&symbols).is_err());
    for d in [i32::MIN,-1,0,1,i32::MAX]{
        symbols.insert("fixture".into(),(i128::from(next)+i128::from(d)) as u64);
        let code=resolve_call(&s,base,&symbols).unwrap();
        assert_eq!(&code[s.relocation_offset..s.relocation_offset+4],&d.to_le_bytes());
    }
    symbols.insert("fixture".into(),next+i32::MAX as u64+1);
    assert!(resolve_call(&s,base,&symbols).is_err());
    assert!(resolve_call(&s,u64::MAX,&symbols).is_err());
}

/// Minimal single-symbol image linker. The body must obey the declared C ABI.
/// This does not parse object files or authenticate foreign code.
pub fn link_body(stub:&CallStub,body:&[u8],base:u64)->Result<Vec<u8>,&'static str>{
    if body.is_empty() || body.len()>1024*1024 || stub.code.len()>4096{return Err("image size limit");}
    let target=base.checked_add(stub.code.len() as u64).ok_or("address overflow")?;
    target.checked_add(body.len() as u64).ok_or("address overflow")?;
    let mut symbols=std::collections::BTreeMap::new();
    symbols.insert(stub.symbol.clone(),target);
    let mut image=resolve_call(stub,base,&symbols)?;
    image.extend_from_slice(body);
    Ok(image)
}
#[test]
fn link_single_body(){
    let stub=emit_constant_call("fixture",&[42]).unwrap();
    // mov rax,rdi; ret
    let body=[0x48,0x89,0xf8,0xc3];
    let image=link_body(&stub,&body,0x400000).unwrap();
    let off=stub.relocation_offset;
    let delta=i32::from_le_bytes(image[off..off+4].try_into().unwrap());
    assert_eq!((off+4) as i64+i64::from(delta),stub.code.len() as i64);
    assert_eq!(&image[stub.code.len()..],&body);
    assert!(link_body(&stub,&[],0).is_err());
    assert!(link_body(&stub,&body,u64::MAX).is_err());
}
