//! Local value numbering for straight-line, deterministic checked SSA.
use std::collections::BTreeMap;
use crate::ssa::{Inst,Program};
pub fn deduplicate(p:&Program)->Result<Program,&'static str>{
    p.verify()?;
    let mut seen=BTreeMap::<(u8,i64,i64),usize>::new();
    let mut ids=Vec::<usize>::with_capacity(p.code.len());
    let mut code=Vec::new();
    for &op in &p.code {
        let (key,rewritten)=match op {
            Inst::Const(n)=>((0,n,0),op),
            Inst::Arg(n)=>((1,n as i64,0),op),
            Inst::Add(a,b)=>{let (a,b)=(ids[a],ids[b]);((2,a as i64,b as i64),Inst::Add(a,b))},
            Inst::Sub(a,b)=>{let (a,b)=(ids[a],ids[b]);((3,a as i64,b as i64),Inst::Sub(a,b))},
            Inst::Mul(a,b)=>{let (a,b)=(ids[a],ids[b]);((4,a as i64,b as i64),Inst::Mul(a,b))},
            Inst::Div(a,b)=>{let (a,b)=(ids[a],ids[b]);((5,a as i64,b as i64),Inst::Div(a,b))},
        };
        // A repeated checked operation can only execute after its identical
        // predecessor succeeded. The first potential trap remains observable.
        let id=*seen.entry(key).or_insert_with(||{let i=code.len();code.push(rewritten);i});
        ids.push(id);
    }
    let q=Program{arity:p.arity,code,result:ids[p.result]};
    q.verify()?;Ok(q)
}
#[test]
fn repeated_division(){
    let p=Program{arity:2,code:vec![Inst::Arg(0),Inst::Arg(1),Inst::Div(0,1),Inst::Div(0,1),Inst::Add(2,3)],result:4};
    let q=deduplicate(&p).unwrap();
    assert_eq!(q.code.len(),4);
    for args in [[84,2],[1,0],[i64::MIN,-1],[i64::MAX,1]] {assert_eq!(p.evaluate(&args),q.evaluate(&args));}
}
