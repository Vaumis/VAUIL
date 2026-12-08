//! Algebraic identities valid for all signed i64 inputs.
use crate::ssa::{Inst,Program};
pub fn simplify(p:&Program)->Result<Program,&'static str>{
    p.verify()?;
    let mut ids:Vec<usize>=Vec::new();
    let mut code:Vec<Inst>=Vec::new();
    for &op in &p.code {
        let constant=|i:usize|match code[ids[i]]{Inst::Const(n)=>Some(n),_=>None};
        let alias=match op{
            Inst::Add(a,b) if constant(b)==Some(0)=>Some(a),
            Inst::Add(a,b) if constant(a)==Some(0)=>Some(b),
            Inst::Sub(a,b) if constant(b)==Some(0)=>Some(a),
            Inst::Mul(a,b) if constant(b)==Some(1)=>Some(a),
            Inst::Mul(a,b) if constant(a)==Some(1)=>Some(b),
            Inst::Div(a,b) if constant(b)==Some(1)=>Some(a),
            _=>None,
        };
        if let Some(i)=alias{ids.push(ids[i]);continue;}
        let rewritten=match op{
            Inst::Add(a,b)=>Inst::Add(ids[a],ids[b]),
            Inst::Sub(a,b) if ids[a]==ids[b]=>Inst::Const(0),
            Inst::Sub(a,b)=>Inst::Sub(ids[a],ids[b]),
            Inst::Mul(a,b) if constant(a)==Some(0)||constant(b)==Some(0)=>Inst::Const(0),
            Inst::Mul(a,b)=>Inst::Mul(ids[a],ids[b]),
            Inst::Div(a,b)=>Inst::Div(ids[a],ids[b]),
            _=>op,
        };
        ids.push(code.len());code.push(rewritten);
    }
    let q=Program{arity:p.arity,code,result:ids[p.result]};
    q.verify()?;Ok(q)
}
#[test]
fn identities_preserve_prior_traps(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(0),Inst::Div(0,1),Inst::Mul(2,1)],result:3};
    let q=simplify(&p).unwrap();
    assert!(matches!(q.code[q.result],Inst::Const(0)));
    assert_eq!(p.evaluate(&[42]),q.evaluate(&[42]));
}
#[test]
fn identities_at_boundaries(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(1),Inst::Div(0,1),Inst::Sub(2,0)],result:3};
    let q=simplify(&p).unwrap();
    for n in [i64::MIN,i64::MAX,0,-1,42]{assert_eq!(p.evaluate(&[n]),q.evaluate(&[n]));}
}
