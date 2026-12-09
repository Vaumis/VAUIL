//! Experimental provider-neutral envelope. Validation is not authentication.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Kind { Task, Result, Review, Clarification, Cancel, Error }
#[derive(Debug,PartialEq,Eq)]
pub struct Envelope {
    pub version:u16,
    pub id:String,
    pub sender:String,
    pub recipient:String,
    pub correlation:Option<String>,
    pub kind:Kind,
    pub payload:Vec<u8>,
}
fn identifier(s:&str)->bool {
    !s.is_empty() && s.len()<=128 && s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'|b':'))
}
impl Envelope {
    pub fn validate(&self)->Result<(),&'static str>{
        if self.version!=1{return Err("unsupported version");}
        if !identifier(&self.id)||!identifier(&self.sender)||!identifier(&self.recipient){return Err("invalid identity");}
        if let Some(c)=&self.correlation {
            if !identifier(c)||c==&self.id{return Err("invalid correlation");}
        }
        if self.kind!=Kind::Task && self.correlation.is_none(){return Err("missing correlation");}
        if self.payload.len()>65536{return Err("payload limit");}
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn task()->Envelope{Envelope{version:1,id:"task-1".into(),sender:"agent.a".into(),recipient:"agent.b".into(),correlation:None,kind:Kind::Task,payload:vec![]}}
    #[test] fn validates(){let mut m=task();assert!(m.validate().is_ok());m.kind=Kind::Result;assert!(m.validate().is_err());m.correlation=Some("prior".into());assert!(m.validate().is_ok());}
    #[test] fn rejects(){let mut m=task();m.version=2;assert!(m.validate().is_err());m.version=1;m.payload=vec![0;65537];assert!(m.validate().is_err());m.payload.clear();m.sender="bad identity".into();assert!(m.validate().is_err());}
}
