//! Restricted ELF64 little-endian x86-64 relocatable object reader.
fn number(b:&[u8],o:usize,n:usize)->Result<u64,&'static str>{
    let s=b.get(o..o.checked_add(n).ok_or("offset overflow")?).ok_or("truncated object")?;
    let mut v=[0;8];v[..n].copy_from_slice(s);Ok(u64::from_le_bytes(v))
}
fn slice(b:&[u8],o:u64,n:u64)->Result<&[u8],&'static str>{
    let start=usize::try_from(o).map_err(|_|"offset overflow")?;
    let len=usize::try_from(n).map_err(|_|"size overflow")?;
    b.get(start..start.checked_add(len).ok_or("offset overflow")?).ok_or("truncated section")
}
#[derive(Debug)]
pub struct Section<'a>{pub name:&'a str,pub kind:u32,pub flags:u64,pub data:&'a [u8]}
pub fn sections(b:&[u8])->Result<Vec<Section<'_>>,&'static str>{
    if b.len()>16*1024*1024 || b.len()<64 || &b[..7]!=b"\x7fELF\x02\x01\x01" || number(b,16,2)?!=1 || number(b,18,2)?!=62 || number(b,20,4)?!=1 || number(b,52,2)?!=64{return Err("unsupported ELF object");}
    let off=number(b,40,8)?;
    let count=number(b,60,2)? as usize;
    let names=number(b,62,2)? as usize;
    if number(b,58,2)?!=64 || count==0 || count>4096 || names==0 || names>=count{return Err("unsupported section table");}
    let table=slice(b,off,(count*64) as u64)?;
    let h=&table[names*64..][..64];
    if number(h,4,4)?!=3{return Err("invalid string table");}
    let strings=slice(b,number(h,24,8)?,number(h,32,8)?)?;
    let mut result=Vec::with_capacity(count);
    for h in table.chunks_exact(64){
        let start=number(h,0,4)? as usize;
        let tail=strings.get(start..).ok_or("invalid name")?;
        let end=tail.iter().position(|x|*x==0).ok_or("unterminated name")?;
        let name=std::str::from_utf8(&tail[..end]).map_err(|_|"invalid name encoding")?;
        let kind=number(h,4,4)? as u32;
        let data=if kind==8{&[][..]}else{slice(b,number(h,24,8)?,number(h,32,8)?)?};
        result.push(Section{name,kind,flags:number(h,8,8)?,data});
    }
    Ok(result)
}
#[test]
fn rejects_invalid_objects(){
    assert!(sections(&[]).is_err());
    assert!(sections(&crate::elf::exit_executable(0)).is_err());
    for n in 0..64{assert!(sections(&vec![0;n]).is_err());}
}
