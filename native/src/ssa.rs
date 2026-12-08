//! Straight-line SSA experiment. Value IDs are instruction indices.
use crate::{Error, checked_add, checked_div};
#[derive(Clone,Copy,Debug)]
pub enum Inst { Const(i64), Arg(usize), Add(usize,usize), Sub(usize,usize), Mul(usize,usize), Div(usize,usize) }
pub struct Program { pub arity:usize, pub code:Vec<Inst>, pub result:usize }
impl Program {
    pub fn verify(&self)->Result<(), &'static str> {
        if self.arity>16 || self.code.is_empty() || self.code.len()>4096 || self.result>=self.code.len() {return Err("limits");}
        for (i,op) in self.code.iter().enumerate() {
            match *op {
                Inst::Arg(a) if a>=self.arity => return Err("argument"),
                Inst::Add(a,b)|Inst::Sub(a,b)|Inst::Mul(a,b)|Inst::Div(a,b) if a>=i || b>=i => return Err("use before definition"),
                _=>{}
            }
        }
        Ok(())
    }
    pub fn live_intervals(&self)->Result<Vec<(usize,usize)>, &'static str> {
        self.verify()?;
        let mut spans:Vec<_>=(0..self.code.len()).map(|i|(i,i)).collect();
        for (i,op) in self.code.iter().enumerate() {
            if let Inst::Add(a,b)|Inst::Sub(a,b)|Inst::Mul(a,b)|Inst::Div(a,b)=*op { spans[a].1=i; spans[b].1=i; }
        }
        spans[self.result].1=self.code.len();
        Ok(spans)
    }
    pub fn evaluate(&self,args:&[i64])->Result<i64,EvalError> {
        self.verify().map_err(EvalError::Invalid)?;
        if args.len()!=self.arity {return Err(EvalError::Invalid("arity"));}
        let mut v:Vec<i64>=Vec::with_capacity(self.code.len());
        for op in &self.code {
            let x=match *op {
                Inst::Const(n)=>n, Inst::Arg(a)=>args[a],
                Inst::Add(a,b)=>checked_add(v[a],v[b]).map_err(EvalError::Arithmetic)?,
                Inst::Sub(a,b)=>v[a].checked_sub(v[b]).ok_or(EvalError::Arithmetic(Error::Overflow))?,
                Inst::Mul(a,b)=>v[a].checked_mul(v[b]).ok_or(EvalError::Arithmetic(Error::Overflow))?,
                Inst::Div(a,b)=>checked_div(v[a],v[b]).map_err(EvalError::Arithmetic)?,
            };
            v.push(x);
        }
        Ok(v[self.result])
    }
}
#[derive(Debug,PartialEq,Eq)]
pub enum EvalError { Invalid(&'static str), Arithmetic(Error) }
#[test]
fn verify_and_evaluate() {
    let mut p=Program{arity:1,code:vec![Inst::Arg(0),Inst::Const(2),Inst::Add(0,1),Inst::Div(2,1)],result:3};
    assert_eq!(p.evaluate(&[82]),Ok(42));
    assert_eq!(p.live_intervals().unwrap(),vec![(0,2),(1,3),(2,3),(3,4)]);
    p.code[0]=Inst::Add(0,1);
    assert_eq!(p.verify(),Err("use before definition"));
}
#[test]
fn unused_trap_is_observable() {
    let p=Program{arity:0,code:vec![Inst::Const(1),Inst::Const(0),Inst::Div(0,1)],result:0};
    assert_eq!(p.evaluate(&[]),Err(EvalError::Arithmetic(Error::DivisionByZero)));
}
