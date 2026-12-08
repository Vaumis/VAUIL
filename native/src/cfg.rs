//! Minimal typed control-flow graph; no SSA values or loops yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value { I64(i64), Bool(bool) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type { I64, Bool }
#[derive(Clone, Copy, Debug)]
pub enum End { Return(Value), Jump(usize), Branch { condition: Value, yes: usize, no: usize } }
pub struct Graph { pub blocks: Vec<End>, pub result: Type }
impl Graph {
    pub fn verify(&self) -> Result<(), &'static str> {
        let n=self.blocks.len();
        if n==0 || n>4096 { return Err("block limit"); }
        let mut reached=vec![false;n];
        reached[0]=true;
        for (i,end) in self.blocks.iter().enumerate() {
            if !reached[i] { return Err("unreachable block"); }
            let mut edge=|j:usize| {
                if j<=i || j>=n { return Err("invalid forward edge"); }
                reached[j]=true; Ok(())
            };
            match *end {
                End::Return(v) => {
                    let ty=match v { Value::I64(_)=>Type::I64, Value::Bool(_)=>Type::Bool };
                    if ty!=self.result { return Err("return type"); }
                }
                End::Jump(j)=>edge(j)?,
                End::Branch{condition,yes,no}=>{
                    if !matches!(condition,Value::Bool(_)) { return Err("condition type"); }
                    edge(yes)?; edge(no)?;
                }
            }
        }
        Ok(())
    }
    pub fn evaluate(&self) -> Result<Value,&'static str> {
        self.verify()?;
        let mut i=0;
        loop { match self.blocks[i] {
            End::Return(v)=>return Ok(v),
            End::Jump(j)=>i=j,
            End::Branch{condition:Value::Bool(b),yes,no}=>i=if b {yes}else{no},
            _=>return Err("condition type"),
        }}
    }
}
#[test]
fn branches() {
    let mut g=Graph{result:Type::I64,blocks:vec![End::Branch{condition:Value::Bool(false),yes:1,no:2},End::Return(Value::I64(1)),End::Return(Value::I64(2))]};
    assert_eq!(g.evaluate(),Ok(Value::I64(2)));
    g.blocks[1]=End::Return(Value::Bool(true));
    assert_eq!(g.verify(),Err("return type"));
    g.blocks[1]=End::Jump(0);
    assert_eq!(g.verify(),Err("invalid forward edge"));
}
