//! Abstract register allocation for straight-line SSA.
//! Inclusive live intervals: operands and result may overlap at an instruction.
//! No ABI mapping or machine emission yet.
use crate::ssa::Program;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Location { Register(usize), Spill(usize) }
pub struct Allocation { pub locations:Vec<Location>, pub spill_slots:usize }
pub fn allocate(p:&Program, registers:usize)->Result<Allocation,&'static str> {
    if registers>32 {return Err("register limit");}
    let spans=p.live_intervals()?;
    let mut owners=vec![None::<usize>;registers];
    let mut locations=Vec::with_capacity(spans.len());
    let mut spill_slots=0;
    for (i,&(start,_)) in spans.iter().enumerate() {
        for owner in &mut owners {
            if let Some(v)=*owner {
                if spans[v].1<start {*owner=None;}
            }
        }
        if let Some(r)=owners.iter().position(Option::is_none) {
            owners[r]=Some(i);
            locations.push(Location::Register(r));
        } else {
            locations.push(Location::Spill(spill_slots));
            spill_slots+=1;
        }
    }
    Ok(Allocation{locations,spill_slots})
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::Inst;
    #[test]
    fn reuse_and_spill() {
        let p=Program{arity:0,code:vec![Inst::Const(2),Inst::Const(3),Inst::Add(0,1),Inst::Const(4),Inst::Add(2,3)],result:4};
        let a=allocate(&p,2).unwrap();
        assert_eq!(a.locations,vec![Location::Register(0),Location::Register(1),Location::Spill(0),Location::Register(0),Location::Register(1)]);
        assert_eq!(a.spill_slots,1);
        let spans=p.live_intervals().unwrap();
        for i in 0..spans.len() { for j in i+1..spans.len() {
            if spans[i].1>=spans[j].0 {assert_ne!(a.locations[i],a.locations[j]);}
        }}
        assert_eq!(allocate(&p,0).unwrap().spill_slots,5);
    }
}
