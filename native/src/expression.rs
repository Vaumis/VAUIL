use crate::{Error, checked_add, checked_div, emit_i64_x86_64, emit_i64_aarch64};

#[derive(Debug)]
pub enum Expr {
    Int(i64),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
}
impl Expr {
    pub fn evaluate(&self) -> Result<i64, Error> {
        match self {
            Self::Int(n) => Ok(*n),
            Self::Add(a,b) => checked_add(a.evaluate()?,b.evaluate()?),
            Self::Sub(a,b) => a.evaluate()?.checked_sub(b.evaluate()?).ok_or(Error::Overflow),
            Self::Mul(a,b) => a.evaluate()?.checked_mul(b.evaluate()?).ok_or(Error::Overflow),
            Self::Div(a,b) => checked_div(a.evaluate()?,b.evaluate()?),
        }
    }
}
pub enum Target { X86_64, Aarch64 }
pub fn compile_constant(expr: &Expr, target: Target) -> Result<Vec<u8>, Error> {
    let value = expr.evaluate()?;
    Ok(match target {
        Target::X86_64 => emit_i64_x86_64(value).to_vec(),
        Target::Aarch64 => emit_i64_aarch64(value).to_vec(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lower() {
        let e = Expr::Mul(Box::new(Expr::Int(6)),Box::new(Expr::Int(7)));
        assert_eq!(compile_constant(&e,Target::X86_64).unwrap(),emit_i64_x86_64(42).to_vec());
        assert_eq!(compile_constant(&e,Target::Aarch64).unwrap(),emit_i64_aarch64(42).to_vec());
    }
    #[test]
    fn overflow() {
        let e = Expr::Add(Box::new(Expr::Int(i64::MAX)),Box::new(Expr::Int(1)));
        assert_eq!(compile_constant(&e,Target::X86_64),Err(Error::Overflow));
    }
}
