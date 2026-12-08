//! Fold only operations proven to succeed. Preserve instruction order and IDs.
use crate::ssa::{Inst,Program};
pub fn fold(p:&Program)->Result<Program,&'static str>{
    p.verify()?;
    let mut code=Vec::with_capacity(p.code.len());
    let mut known:Vec<Option<i64>>=Vec::with_capacity(p.code.len());
    for &op in &p.code {
        let pair=|a:usize,b:usize| Some((known[a]?,known[b]?));
        let value=match op {
            Inst::Const(n)=>Some(n),Inst::Arg(_)=>None,
            Inst::Add(a,b)=>pair(a,b).and_then(|(x,y)|x.checked_add(y)),
            Inst::Sub(a,b)=>pair(a,b).and_then(|(x,y)|x.checked_sub(y)),
            Inst::Mul(a,b)=>pair(a,b).and_then(|(x,y)|x.checked_mul(y)),
            Inst::Div(a,b)=>pair(a,b).and_then(|(x,y)|x.checked_div(y)),
        };
        code.push(value.map(Inst::Const).unwrap_or(op));
        known.push(value);
    }
    let result=Program{arity:p.arity,code,result:p.result};
    result.verify()?;
    Ok(result)
}
#[test]
fn folds_success_but_preserves_traps(){
    let p=Program{arity:0,code:vec![Inst::Const(40),Inst::Const(2),Inst::Add(0,1),Inst::Const(0),Inst::Div(2,3)],result:2};
    let q=fold(&p).unwrap();
    assert!(matches!(q.code[2],Inst::Const(42)));
    assert!(matches!(q.code[4],Inst::Div(2,3)));
    assert_eq!(p.evaluate(&[]),q.evaluate(&[]));
}
#[test]
fn preserves_dynamic_inputs(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(2),Inst::Mul(0,1)],result:2};
    let q=fold(&p).unwrap();
    for n in [0,-1,42,i64::MAX,i64::MIN] {assert_eq!(p.evaluate(&[n]),q.evaluate(&[n]));}
}
