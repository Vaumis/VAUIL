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
