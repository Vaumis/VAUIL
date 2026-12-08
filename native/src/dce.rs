//! Conservative dead-code elimination after constant folding.
use crate::ssa::{Inst,Program};
pub fn eliminate(p:&Program)->Result<Program,&'static str>{
    p.verify()?;
    let mut live=vec![false;p.code.len()];
    live[p.result]=true;
    for (i,&op) in p.code.iter().enumerate().rev(){
        match op {
            Inst::Add(a,b)|Inst::Sub(a,b)|Inst::Mul(a,b)|Inst::Div(a,b)=>{
                // Checked operations may trap even if their result is unused.
                live[i]=true;live[a]=true;live[b]=true;
            }
            _=>{}
        }
    }
    let mut ids=vec![usize::MAX;p.code.len()];
    let mut code=Vec::new();
    for (i,&op) in p.code.iter().enumerate(){
        if !live[i]{continue;}
        ids[i]=code.len();
        code.push(match op{
            Inst::Add(a,b)=>Inst::Add(ids[a],ids[b]),
            Inst::Sub(a,b)=>Inst::Sub(ids[a],ids[b]),
            Inst::Mul(a,b)=>Inst::Mul(ids[a],ids[b]),
            Inst::Div(a,b)=>Inst::Div(ids[a],ids[b]),
            _=>op,
        });
    }
    let q=Program{arity:p.arity,code,result:ids[p.result]};
    q.verify()?;Ok(q)
}
pub fn optimize(p:&Program)->Result<Program,&'static str>{
    eliminate(&crate::cse::deduplicate(&crate::simplify::simplify(&crate::fold::fold(p)?)?)?)
}
#[test]
fn removes_folded_operands(){
    let p=Program{arity:0,code:vec![Inst::Const(40),Inst::Const(2),Inst::Add(0,1)],result:2};
    let q=optimize(&p).unwrap();
    assert_eq!(q.code.len(),1);
    assert_eq!(q.evaluate(&[]),Ok(42));
}
#[test]
fn retains_unused_traps_and_order(){
    let p=Program{arity:1,code:vec![Inst::Const(99),Inst::Arg(0),Inst::Const(1),Inst::Add(1,2),Inst::Const(0),Inst::Div(2,4)],result:2};
    let q=optimize(&p).unwrap();
    assert_eq!(q.code.len(),5);
    for n in [0,i64::MAX,i64::MIN]{assert_eq!(p.evaluate(&[n]),q.evaluate(&[n]));}
}
