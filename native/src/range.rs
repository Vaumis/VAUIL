//! Sound intervals for values on successful execution paths.
use crate::ssa::{Inst,Program};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Range{pub lo:i64,pub hi:i64}
impl Range{
    pub const FULL:Self=Self{lo:i64::MIN,hi:i64::MAX};
    fn point(n:i64)->Self{Self{lo:n,hi:n}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Fact{pub range:Range,pub nontrapping:bool}
fn bounded(lo:i128,hi:i128)->Fact{
    if lo>=i64::MIN as i128 && hi<=i64::MAX as i128 {
        Fact{range:Range{lo:lo as i64,hi:hi as i64},nontrapping:true}
    }else{Fact{range:Range::FULL,nontrapping:false}}
}
pub fn analyze(p:&Program)->Result<Vec<Fact>,&'static str>{
    p.verify()?;
    let mut facts:Vec<Fact>=Vec::with_capacity(p.code.len());
    for &op in &p.code{
        let pair=|a:usize,b:usize|(facts[a].range,facts[b].range);
        let f=match op{
            Inst::Const(n)=>Fact{range:Range::point(n),nontrapping:true},
            Inst::Arg(_)=>Fact{range:Range::FULL,nontrapping:true},
            Inst::Add(a,b)=>{let(x,y)=pair(a,b);bounded(x.lo as i128+y.lo as i128,x.hi as i128+y.hi as i128)},
            Inst::Sub(a,b)=>{let(x,y)=pair(a,b);bounded(x.lo as i128-y.hi as i128,x.hi as i128-y.lo as i128)},
            Inst::Mul(a,b)=>{let(x,y)=pair(a,b);let v=[x.lo as i128*y.lo as i128,x.lo as i128*y.hi as i128,x.hi as i128*y.lo as i128,x.hi as i128*y.hi as i128];bounded(*v.iter().min().unwrap(),*v.iter().max().unwrap())},
            Inst::Div(a,b)=>{let(x,y)=pair(a,b);let safe=(y.lo>0||y.hi<0)&&!(x.lo==i64::MIN&&y.lo<=-1&&y.hi>=-1);
                if safe{let v=[x.lo/y.lo,x.lo/y.hi,x.hi/y.lo,x.hi/y.hi];Fact{range:Range{lo:*v.iter().min().unwrap(),hi:*v.iter().max().unwrap()},nontrapping:true}}
                else{Fact{range:Range::FULL,nontrapping:false}}
            }
        };
        facts.push(f);
    }
    Ok(facts)
}
#[test]
fn bounds_and_traps(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(2),Inst::Const(3),Inst::Mul(1,2),Inst::Add(0,3),Inst::Div(0,1)],result:5};
    let f=analyze(&p).unwrap();
    assert_eq!(f[3],Fact{range:Range::point(6),nontrapping:true});
    assert!(!f[4].nontrapping);
    assert!(f[5].nontrapping);
}
#[test]
fn division_overflow_not_proven_safe(){
    let p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(-1),Inst::Div(0,1)],result:2};
    assert!(!analyze(&p).unwrap()[2].nontrapping);
}
