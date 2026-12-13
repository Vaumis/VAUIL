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
// Bound each NUL search even when many names point into the same string table.
fn bounded_name(tail:&[u8])->Result<&str,&'static str>{
    let end=tail.iter().take(1025).position(|x|*x==0).ok_or("unterminated or oversized name")?;
    std::str::from_utf8(&tail[..end]).map_err(|_|"invalid name encoding")
}
#[test]
fn bounded_elf_names(){
    let mut name=vec![b'a';1024];name.push(0);
    assert_eq!(bounded_name(&name).unwrap().len(),1024);
    name.insert(0,b'a');
    assert!(bounded_name(&name).is_err());
    assert!(bounded_name(b"no terminator").is_err());
    assert!(bounded_name(&[255,0]).is_err());
    assert_eq!(bounded_name(b"\0").unwrap(),"");
}
#[derive(Debug)]
pub struct Section<'a>{pub name:&'a str,pub kind:u32,pub flags:u64,pub data:&'a [u8],pub link:u32,pub entry_size:u64,pub info:u32}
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
        let name=bounded_name(tail)?;
        let kind=number(h,4,4)? as u32;
        let data=if kind==8{&[][..]}else{slice(b,number(h,24,8)?,number(h,32,8)?)?};
        result.push(Section{name,kind,flags:number(h,8,8)?,data,link:number(h,40,4)? as u32,entry_size:number(h,56,8)?,info:number(h,44,4)? as u32});
    }
    Ok(result)
}
#[test]
fn rejects_invalid_objects(){
    assert!(sections(&[]).is_err());
    assert!(sections(&crate::elf::exit_executable(0)).is_err());
    for n in 0..64{assert!(sections(&vec![0;n]).is_err());}
}

#[derive(Debug,PartialEq,Eq)]
pub struct Symbol<'a>{pub name:&'a str,pub info:u8,pub section:u16,pub value:u64,pub size:u64}
pub fn symbols<'a>(sections:&[Section<'a>],index:usize)->Result<Vec<Symbol<'a>>,&'static str>{
    let s=sections.get(index).ok_or("invalid symbol table index")?;
    if s.kind!=2 || s.entry_size!=24 || s.data.len()%24!=0 || s.data.len()/24>65536{return Err("unsupported symbol table");}
    let strings=sections.get(s.link as usize).ok_or("invalid symbol strings")?;
    if strings.kind!=3{return Err("invalid symbol strings");}
    let mut out=Vec::new();
    for e in s.data.chunks_exact(24){
        let tail=strings.data.get(number(e,0,4)? as usize..).ok_or("invalid symbol name")?;
        let name=bounded_name(tail)?;
        let section=number(e,6,2)? as u16;
        if section==0xffff || (section<0xff00 && section as usize>=sections.len()){return Err("unsupported symbol section");}
        out.push(Symbol{name,info:e[4],section,value:number(e,8,8)?,size:number(e,16,8)?});
    }
    Ok(out)
}
#[test]
fn symbol_fixture(){
    let mut entry=[0u8;24];entry[0]=1;entry[4]=0x12;entry[6]=1;entry[16]=4;
    let sections=[
        Section{name:".strtab",kind:3,flags:0,data:b"\0fixture\0",link:0,entry_size:0,info:0},
        Section{name:".text",kind:1,flags:6,data:&[0;4],link:0,entry_size:0,info:0},
        Section{name:".symtab",kind:2,flags:0,data:&entry,link:0,entry_size:24,info:0}
    ];
    assert_eq!(symbols(&sections,2).unwrap(),vec![Symbol{name:"fixture",info:0x12,section:1,value:0,size:4}]);
    assert!(symbols(&sections,1).is_err());
}

#[derive(Debug,PartialEq,Eq)]
pub struct Relocation {pub offset:u64,pub symbol:u32,pub kind:u32,pub addend:i64}
pub fn relocations(sections:&[Section<'_>],index:usize)->Result<Vec<Relocation>,&'static str>{
    let s=sections.get(index).ok_or("invalid relocation index")?;
    if s.kind!=4 || s.entry_size!=24 || s.data.len()%24!=0 || s.data.len()/24>65536{return Err("unsupported relocation table");}
    let count=symbols(sections,s.link as usize)?.len();
    relocations_with_count(sections,index,count,true)
}
// Only used once the referenced symbol table has been fully validated.
fn relocations_with_count(sections:&[Section<'_>],index:usize,count:usize,allow_got:bool)->Result<Vec<Relocation>,&'static str>{
    let s=sections.get(index).ok_or("invalid relocation index")?;
    if s.kind!=4 || s.entry_size!=24 || s.data.len()%24!=0 || s.data.len()/24>65536{return Err("unsupported relocation table");}
    let target=sections.get(s.info as usize).ok_or("invalid relocation target")?;
    if s.info==0 || target.kind!=1{return Err("unsupported relocation target");}
    let mut out=Vec::new();
    for e in s.data.chunks_exact(24){
        let offset=number(e,0,8)?;
        let info=number(e,8,8)?;
        let symbol=(info>>32) as u32;
        let kind=info as u32;
        if symbol as usize>=count{return Err("invalid relocation symbol");}
        let width=match kind{1=>8,2|4=>4,9|41|42 if allow_got=>4,_=>return Err("unsupported relocation kind")};
        if offset.checked_add(width).ok_or("relocation overflow")?>target.data.len() as u64{return Err("relocation outside target");}
        out.push(Relocation{offset,symbol,kind,addend:number(e,16,8)? as i64});
    }
    Ok(out)
}
#[test]
fn relocation_fixture(){
    let sym=[0u8;24];
    let mut rel=[0u8;24];rel[8]=2;rel[16..24].copy_from_slice(&(-4i64).to_le_bytes());
    let sections=[
        Section{name:".strtab",kind:3,flags:0,data:b"\0",link:0,entry_size:0,info:0},
        Section{name:".text",kind:1,flags:6,data:&[0;4],link:0,entry_size:0,info:0},
        Section{name:".symtab",kind:2,flags:0,data:&sym,link:0,entry_size:24,info:0},
        Section{name:".rela.text",kind:4,flags:0,data:&rel,link:2,entry_size:24,info:1}
    ];
    assert_eq!(relocations(&sections,3).unwrap(),vec![Relocation{offset:0,symbol:0,kind:2,addend:-4}]);
    assert!(relocations(&sections,1).is_err());
}

/// Apply already resolved relocations to a copy. No partial mutation on failure.
/// Symbol addresses must be supplied by the explicit link manifest.
pub fn apply_relocations(data:&[u8],base:u64,records:&[Relocation],addresses:&[Option<u64>])->Result<Vec<u8>,&'static str>{
    if data.len()>16*1024*1024 || records.len()>65536{return Err("relocation resource limit");}
    base.checked_add(data.len() as u64).ok_or("address overflow")?;
    let mut out=data.to_vec();
    let mut used=std::collections::BTreeSet::new();
    for r in records{
        let s=i128::from(addresses.get(r.symbol as usize).copied().flatten().ok_or("unresolved symbol")?);
        let p=i128::from(base)+i128::from(r.offset);
        let v=s+i128::from(r.addend);
        let bytes=match r.kind{
            1=>u64::try_from(v).map_err(|_|"absolute relocation overflow")?.to_le_bytes().to_vec(),
            2|4=>i32::try_from(v-p).map_err(|_|"relative relocation overflow")?.to_le_bytes().to_vec(),
            _=>return Err("unsupported relocation kind")
        };
        let start=usize::try_from(r.offset).map_err(|_|"offset overflow")?;
        let end=start.checked_add(bytes.len()).ok_or("offset overflow")?;
        let dest=out.get_mut(start..end).ok_or("relocation outside target")?;
        for i in start..end{if !used.insert(i){return Err("overlapping relocations");}}
        dest.copy_from_slice(&bytes);
    }
    Ok(out)
}
#[test]
fn checked_relocation_application(){
    let r=Relocation{offset:0,symbol:0,kind:2,addend:-4};
    assert_eq!(apply_relocations(&[0;4],0x1000,&[r],&[Some(0x1010)]).unwrap(),12i32.to_le_bytes());
    let r=Relocation{offset:0,symbol:0,kind:1,addend:0};
    assert!(apply_relocations(&[0;4],0,&[r],&[Some(1)]).is_err());
    let r=Relocation{offset:0,symbol:0,kind:4,addend:0};
    assert!(apply_relocations(&[0;4],0,&[r],&[Some(u64::MAX)]).is_err());
}

#[test]
fn unresolved_and_overlap_rejected(){
    let r=Relocation{offset:0,symbol:0,kind:1,addend:0};
    assert!(apply_relocations(&[0;8],0,&[r],&[None]).is_err());
    let a=Relocation{offset:0,symbol:0,kind:1,addend:0};
    let b=Relocation{offset:4,symbol:0,kind:2,addend:0};
    assert!(apply_relocations(&[0;8],0,&[a,b],&[Some(0)]).is_err());
    let r=Relocation{offset:0,symbol:0,kind:1,addend:0};
    assert_eq!(apply_relocations(&[0;8],0,&[r],&[Some(0)]).unwrap(),[0;8]);
}

/// Resolve section-relative symbols and explicitly permitted external names.
/// Unsupported special sections and unplaced sections remain unresolved.
pub fn resolve_symbols(sections:&[Section<'_>],syms:&[Symbol<'_>],bases:&[Option<u64>],externals:&std::collections::BTreeMap<String,u64>)->Result<Vec<Option<u64>>,&'static str>{
    if sections.len()>4096 || syms.len()>65536 || bases.len()!=sections.len() || externals.len()>65536{return Err("symbol resolution limit");}
    let mut out=Vec::with_capacity(syms.len());
    for s in syms{
        let address=match s.section{
            0=>if s.name.is_empty() || s.info>>4!=1 {None}else{externals.get(s.name).copied()},
            0xff00..=0xffff=>None,
            n=>{
                let section=sections.get(n as usize).ok_or("invalid symbol section")?;
                let end=s.value.checked_add(s.size).ok_or("symbol extent overflow")?;
                if section.kind!=1 || section.flags&2==0 {None}
                else if end>section.data.len() as u64{return Err("symbol outside section");}
                else{match bases[n as usize]{Some(base)=>{base.checked_add(section.data.len() as u64).ok_or("section address overflow")?;Some(base.checked_add(s.value).ok_or("symbol address overflow")?)},None=>None}}
            }
        };
        out.push(address);
    }
    Ok(out)
}
#[test]
fn explicit_symbol_resolution(){
    let sections=[
        Section{name:"",kind:0,flags:0,data:&[],link:0,entry_size:0,info:0},
        Section{name:".text",kind:1,flags:6,data:&[0;8],link:0,entry_size:0,info:0}
    ];
    let syms=[
        Symbol{name:"local",info:0x02,section:1,value:2,size:4},
        Symbol{name:"allowed",info:0x12,section:0,value:0,size:0},
        Symbol{name:"denied",info:0x12,section:0,value:0,size:0},
        Symbol{name:"special",info:0x12,section:0xfff1,value:0,size:0}
    ];
    let mut ext=std::collections::BTreeMap::new();ext.insert("allowed".to_string(),0);
    assert_eq!(resolve_symbols(&sections,&syms,&[None,Some(100)],&ext).unwrap(),vec![Some(102),Some(0),None,None]);
    assert!(resolve_symbols(&sections,&syms,&[None,Some(u64::MAX)],&ext).is_err());
    let bad=Symbol{name:"bad",info:0x12,section:1,value:7,size:2};
    assert!(resolve_symbols(&sections,&[bad],&[None,Some(100)],&ext).is_err());
}

/// Link one placed executable section using a single explicit symbol table.
/// Reject unsupported relocation formats and mixed symbol tables.
pub fn link_section(sections:&[Section<'_>],target:usize,bases:&[Option<u64>],externals:&std::collections::BTreeMap<String,u64>)->Result<Vec<u8>,&'static str>{
    if sections.len()>4096 || bases.len()!=sections.len(){return Err("invalid placement");}
    let t=sections.get(target).ok_or("invalid target")?;
    if target==0 || t.kind!=1 || t.flags&6!=6 || t.flags&1!=0{return Err("unsupported executable section");}
    let base=bases[target].ok_or("unplaced target")?;
    let mut table=None;
    let mut validated=Vec::new();
    let mut records=Vec::new();
    for (i,s) in sections.iter().enumerate(){
        if s.info as usize!=target{continue;}
        if s.kind==9{return Err("unsupported REL table");}
        if s.kind!=4{continue;}
        if table.is_some_and(|v|v!=s.link){return Err("mixed symbol tables");}
        if table.is_none(){validated=symbols(sections,s.link as usize)?;table=Some(s.link);}
        if records.len().checked_add(s.data.len()/24).ok_or("relocation limit")?>65536{return Err("relocation limit");}
        records.extend(relocations_with_count(sections,i,validated.len(),false)?);
    }
    let addresses=match table{
        Some(_)=>resolve_symbols(sections,&validated,bases,externals)?,
        None=>Vec::new()
    };
    apply_relocations(t.data,base,&records,&addresses)
}
#[test]
fn link_section_fixture(){
    let mut sym=[0u8;48];sym[24]=1;sym[28]=0x12;
    let mut rel=[0u8;24];rel[0]=1;rel[8]=4;rel[12]=1;
    rel[16..24].copy_from_slice(&(-4i64).to_le_bytes());
    let sections=[
        Section{name:"",kind:0,flags:0,data:&[],link:0,entry_size:0,info:0},
        Section{name:".text",kind:1,flags:6,data:&[0xe8,0,0,0,0,0xc3],link:0,entry_size:0,info:0},
        Section{name:".strtab",kind:3,flags:0,data:b"\0callee\0",link:0,entry_size:0,info:0},
        Section{name:".symtab",kind:2,flags:0,data:&sym,link:2,entry_size:24,info:0},
        Section{name:".rela.text",kind:4,flags:0,data:&rel,link:3,entry_size:24,info:1}
    ];
    let bases=[None,Some(0x1000),None,None,None];
    let mut ext=std::collections::BTreeMap::new();
    assert!(link_section(&sections,1,&bases,&ext).is_err());
    ext.insert("callee".to_string(),0x1010);
    assert_eq!(link_section(&sections,1,&bases,&ext).unwrap(),[0xe8,11,0,0,0,0xc3]);
    assert!(link_section(&sections,2,&bases,&ext).is_err());
}

/// Restricted static multi-object linker. Each input must contain one .text
/// section and no other nonempty allocated section. Exports/imports are explicit.
/// Foreign code is trusted native code, not sandboxed by this linker.
pub fn link_text_objects(
    objects:&[&[u8]],base:u64,exports:&[(&str,usize)],imports:&[&[&str]]
)->Result<(Vec<u8>,std::collections::BTreeMap<String,u64>),&'static str>{
    use std::collections::{BTreeMap,BTreeSet};
    if objects.is_empty() || objects.len()>64 || imports.len()!=objects.len() || exports.len()>4096{return Err("object link limit");}
    let mut total=0usize;
    let mut parsed=Vec::new();
    let mut placements=Vec::new();
    let mut image=Vec::new();
    for bytes in objects{
        total=total.checked_add(bytes.len()).ok_or("object size overflow")?;
        if total>32*1024*1024{return Err("object link limit");}
        let secs=sections(bytes)?;
        let mut candidates=secs.iter().enumerate().filter(|(_,s)|s.name==".text");
        let (target,t)=candidates.next().ok_or("missing text")?;
        if candidates.next().is_some() || t.kind!=1 || t.flags&7!=6 || t.data.is_empty(){return Err("unsupported text");}
        let headers=slice(bytes,number(bytes,40,8)?,(secs.len()*64) as u64)?;
        for (i,s) in secs.iter().enumerate(){
            let h=&headers[i*64..][..64];
            if i!=target && s.flags&2!=0 && number(h,32,8)?!=0{return Err("unsupported allocated section");}
        }
        let align=number(&headers[target*64..][..64],48,8)?.max(1);
        if !align.is_power_of_two() || align>4096{return Err("unsupported text alignment");}
        let cursor=base.checked_add(image.len() as u64).ok_or("address overflow")?;
        let padding=((align-cursor%align)%align) as usize;
        let start=image.len().checked_add(padding).ok_or("image overflow")?;
        let end=start.checked_add(t.data.len()).ok_or("image overflow")?;
        if end>2*1024*1024{return Err("image limit");}
        base.checked_add(end as u64).ok_or("address overflow")?;
        image.resize(end,0xcc);
        placements.push((target,start,end));
        parsed.push(secs);
    }
    let mut public=BTreeMap::new();
    for &(name,owner) in exports{
        if name.is_empty() || name.len()>1024{return Err("invalid export");}
        let secs=parsed.get(owner).ok_or("invalid export owner")?;
        let (target,start,end)=placements[owner];
        let mut tables=secs.iter().enumerate().filter(|(_,s)|s.kind==2);
        let (table,_)=tables.next().ok_or("missing symbol table")?;
        if tables.next().is_some(){return Err("multiple symbol tables");}
        let syms=symbols(secs,table)?;
        let mut matches=syms.iter().filter(|s|s.name==name && s.info==0x12 && s.section as usize==target);
        let sym=matches.next().ok_or("missing function export")?;
        if matches.next().is_some() || sym.size==0 || sym.value.checked_add(sym.size).ok_or("export extent overflow")?>(end-start) as u64{return Err("invalid function export");}
        let address=base.checked_add(start as u64).and_then(|v|v.checked_add(sym.value)).ok_or("export address overflow")?;
        if public.insert(name.to_string(),address).is_some(){return Err("duplicate export");}
    }
    for (i,secs) in parsed.iter().enumerate(){
        let (target,start,end)=placements[i];
        if imports[i].len()>4096{return Err("import limit");}
        let mut permitted=BTreeMap::new();
        let mut seen=BTreeSet::new();
        for &name in imports[i]{
            if !seen.insert(name){return Err("duplicate import");}
            permitted.insert(name.to_string(),*public.get(name).ok_or("unknown import")?);
        }
        let mut bases=vec![None;secs.len()];
        bases[target]=Some(base.checked_add(start as u64).ok_or("address overflow")?);
        let linked=link_section(secs,target,&bases,&permitted)?;
        image[start..end].copy_from_slice(&linked);
    }
    Ok((image,public))
}

/// Read a bounded regular Unix ar archive. Only short portable member names
/// are supported; GNU symbol indexes are ignored, never used for resolution.
/// Thin archives, long-name tables, BSD extensions and duplicate names fail.
pub fn archive_members(bytes:&[u8])->Result<std::collections::BTreeMap<&str,&[u8]>,&'static str>{
    if bytes.len()>32*1024*1024 || !bytes.starts_with(b"!<arch>\n"){return Err("unsupported archive");}
    let mut members=std::collections::BTreeMap::new();
    let mut pos=8usize;
    let mut count=0usize;
    while pos<bytes.len(){
        count+=1;
        if count>4096{return Err("archive member limit");}
        let header=bytes.get(pos..pos.checked_add(60).ok_or("archive overflow")?).ok_or("truncated archive header")?;
        if &header[58..60]!=b"`\n"{return Err("invalid archive header");}
        let name=std::str::from_utf8(&header[..16]).map_err(|_|"invalid archive name")?.trim_end_matches(' ');
        let size=std::str::from_utf8(&header[48..58]).map_err(|_|"invalid archive size")?.trim_matches(' ');
        if size.is_empty() || !size.bytes().all(|b|b.is_ascii_digit()){return Err("invalid archive size");}
        let size:usize=size.parse().map_err(|_|"archive size overflow")?;
        let start=pos+60;
        let end=start.checked_add(size).ok_or("archive size overflow")?;
        let body=bytes.get(start..end).ok_or("truncated archive member")?;
        pos=end;
        if size%2!=0{
            if bytes.get(pos)!=Some(&b'\n'){return Err("invalid archive padding");}
            pos+=1;
        }
        if name=="/" || name=="/SYM64/"{continue;}
        let name=name.strip_suffix('/').ok_or("unsupported archive member name")?;
        if name.is_empty() || !name.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'.'|b'_'|b'-')) || name=="." || name==".."{return Err("unsupported archive member name");}
        if members.insert(name,body).is_some(){return Err("duplicate archive member");}
    }
    Ok(members)
}
/// Select archive members explicitly, in manifest order. No extraction to disk.
pub fn link_archive_text(bytes:&[u8],selection:&[&str],base:u64,exports:&[(&str,usize)],imports:&[&[&str]])->Result<(Vec<u8>,std::collections::BTreeMap<String,u64>),&'static str>{
    if selection.is_empty() || selection.len()>64{return Err("archive selection limit");}
    let members=archive_members(bytes)?;
    let mut seen=std::collections::BTreeSet::new();
    let mut objects=Vec::new();
    for &name in selection{
        if !seen.insert(name){return Err("duplicate selected member");}
        objects.push(*members.get(name).ok_or("missing archive member")?);
    }
    link_text_objects(&objects,base,exports,imports)
}
#[test]
fn archive_boundaries(){
    fn member(name:&str,body:&[u8])->Vec<u8>{
        let mut b=format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",0,0,0,644,body.len()).into_bytes();
        b.extend(body);
        if body.len()%2!=0{b.push(b'\n');}
        b
    }
    let mut b=b"!<arch>\n".to_vec();
    b.extend(member("foo.o/",b"abc"));
    assert_eq!(archive_members(&b).unwrap()["foo.o"],b"abc");
    assert!(archive_members(&b[..b.len()-1]).is_err());
    let mut duplicate=b.clone();duplicate.extend(member("foo.o/",b"def"));
    assert!(archive_members(&duplicate).is_err());
    let mut path=b"!<arch>\n".to_vec();path.extend(member("../bad/",b"x"));
    assert!(archive_members(&path).is_err());
    assert!(archive_members(b"!<thin>\n").is_err());
    assert!(link_archive_text(&b,&["missing.o"],0,&[],&[&[]]).is_err());
}

/// Link one restricted ELF object containing .text and read-only constants.
/// Addresses must be provided by the segmented executable layout. Relocations
/// into .rodata, writable sections and external symbols are not supported.
pub fn link_readonly_object(bytes:&[u8],text_base:u64,rodata_base:u64)
    ->Result<(Vec<u8>,Vec<u8>),&'static str>
{
    let secs=sections(bytes)?;
    let mut texts=secs.iter().enumerate().filter(|(_,s)|s.name==".text");
    let (text,t)=texts.next().ok_or("missing text")?;
    if texts.next().is_some() || t.kind!=1 || t.flags!=6 || t.data.is_empty() {
        return Err("unsupported text");
    }
    let mut constants=secs.iter().enumerate().filter(|(_,s)|s.name==".rodata");
    let (ro,r)=constants.next().ok_or("missing rodata")?;
    if constants.next().is_some() || r.kind!=1 || r.flags!=2 || r.data.is_empty() {
        return Err("unsupported rodata");
    }
    if t.data.len()>2*1024*1024 || r.data.len()>2*1024*1024 {
        return Err("section size limit");
    }
    let headers=slice(bytes,number(bytes,40,8)?,(secs.len()*64) as u64)?;
    for (i,s) in secs.iter().enumerate(){
        let h=&headers[i*64..][..64];
        if i!=text && i!=ro && s.flags&2!=0 && number(h,32,8)?!=0 {
            return Err("unsupported allocated section");
        }
        if s.name==".note.GNU-stack" && s.flags&4!=0 {
            return Err("executable stack not supported");
        }
        if (s.kind==4 || s.kind==9) && s.info as usize==ro {
            return Err("rodata relocations not supported");
        }
    }
    for (index,base) in [(text,text_base),(ro,rodata_base)] {
        let align=number(&headers[index*64..][..64],48,8)?.max(1);
        if !align.is_power_of_two() || align>4096 || base%align!=0 {
            return Err("unsupported section alignment");
        }
    }
    let text_end=text_base.checked_add(t.data.len() as u64).ok_or("address overflow")?;
    rodata_base.checked_add(r.data.len() as u64).ok_or("address overflow")?;
    if rodata_base%4096!=0 || (text_end-1)/4096>=rodata_base/4096 {
        return Err("overlapping segment pages");
    }
    let mut bases=vec![None;secs.len()];
    bases[text]=Some(text_base);
    bases[ro]=Some(rodata_base);
    let linked=link_section(&secs,text,&bases,&std::collections::BTreeMap::new())?;
    Ok((linked,r.data.to_vec()))
}

/// A linked segmented image. The caller replaces the reserved prefix
/// bytes in code with a trusted entry stub before ELF emission.
#[derive(Debug, PartialEq, Eq)]
pub struct SegmentedObject {
    pub code: Vec<u8>,
    pub rodata: Vec<u8>,
    pub data: Vec<u8>,
    pub bss: usize,
    pub entry: u64,
}

/// Preserve the single-object API using the same checked multi-object engine.
pub fn link_segmented_object(bytes:&[u8],prefix:usize,entry:&str)
    ->Result<SegmentedObject,&'static str>
{
    link_segmented_objects(&[bytes],prefix,&[(entry,0)],&[&[]],entry)
}

struct SegmentPart {
    section: usize,
    size: usize,
    align: usize,
    slot: usize,
    offset: usize,
}
struct SegmentedInput<'a> {
    sections: Vec<Section<'a>>,
    parts: Vec<SegmentPart>,
    part_lookup: Vec<Option<usize>>,
    table: usize,
    symbols: Vec<Symbol<'a>>,
}
// Classify normal and compiler-split section names, not their contents.
fn is_relro(name:&str)->bool{
    name==".data.rel.ro" || name.starts_with(".data.rel.ro.")
}
fn segment_slot(name:&str)->Option<usize>{
    // All static relocations are applied before emission; these bytes are
    // mapped read-only from first execution, not in the writable segment.
    if is_relro(name){return Some(1);}
    [".text",".rodata",".data",".bss"].iter().position(|base|
        name==*base || name.strip_prefix(*base).is_some_and(|s|s.starts_with('.') && s.len()>1))
}
fn segment_flags_valid(s:&Section<'_>,slot:usize)->bool{
    let (kind,flags)=[(1,6),(1,2),(1,3),(8,3)][slot];
    if s.kind!=kind{return false;}
    if is_relro(s.name){return slot==1 && s.flags==3;}
    if s.flags==flags{return true;}
    // Retain mergeable read-only entries verbatim: no merging/deduplication.
    if slot!=1 || !matches!(s.flags,0x12|0x32) || s.entry_size==0 ||
        s.entry_size>4096 || (s.data.len() as u64)%s.entry_size!=0{return false;}
    if s.flags&0x20!=0{
        let width=s.entry_size as usize;
        if !matches!(width,1|2|4){return false;}
        if !s.data.is_empty() && !s.data.ends_with(&[0;4][..width]){return false;}
    }
    true
}
#[test]
fn split_section_classification(){
    assert_eq!(segment_slot(".text.fixture"),Some(0));
    assert_eq!(segment_slot(".rodata.str1.1"),Some(1));
    assert_eq!(segment_slot(".data.rel.local"),Some(2));
    assert_eq!(segment_slot(".data.rel.ro.local.pointer"),Some(1));
    assert_eq!(segment_slot(".bss.state"),Some(3));
    assert_eq!(segment_slot(".textual"),None);
    assert_eq!(segment_slot(".text."),None);
    assert_eq!(segment_slot(".tdata"),None);
    let mut s=Section{name:".rodata.str1.1",kind:1,flags:0x32,data:b"a\0",link:0,entry_size:1,info:0};
    assert!(segment_flags_valid(&s,1));
    s.flags|=1;
    assert!(!segment_flags_valid(&s,1));
    s.flags=0x32;s.data=b"ab";
    assert!(!segment_flags_valid(&s,1));
    s.data=b"a\0";s.entry_size=0;
    assert!(!segment_flags_valid(&s,1));
    s.name=".data.rel.ro.pointer";s.flags=3;
    assert!(segment_flags_valid(&s,1));
    assert!(!segment_flags_valid(&s,2));
    s.flags=7;
    assert!(!segment_flags_valid(&s,1));
}

fn segmented_input(bytes:&[u8])->Result<SegmentedInput<'_>,&'static str>{
    const LIMIT:usize=2*1024*1024;
    let secs=sections(bytes)?;
    let headers=slice(bytes,number(bytes,40,8)?,(secs.len()*64) as u64)?;
    let mut parts=Vec::new();
    let mut part_lookup=vec![None;secs.len()];
    for (i,s) in secs.iter().enumerate(){
        let h=&headers[i*64..][..64];
        let size=number(h,32,8)?;
        if s.name==".note.GNU-stack" && s.flags&4!=0 {
            return Err("executable stack not supported");
        }
        let slot=match segment_slot(s.name){
            Some(slot)=>slot,
            None=>{if s.flags&2!=0 && size!=0{return Err("unsupported allocated section");}continue;}
        };
        if !segment_flags_valid(s,slot){return Err("unsupported segment");}
        let align=number(h,48,8)?.max(1);
        if size>LIMIT as u64 || align>4096 || !align.is_power_of_two(){
            return Err("unsupported segment size or alignment");
        }
        if size!=0{
            part_lookup[i]=Some(parts.len());
            parts.push(SegmentPart{section:i,size:size as usize,align:align as usize,slot,offset:0});
        }
    }
    if parts.is_empty(){return Err("no allocated content");}
    let mut tables=secs.iter().enumerate().filter(|(_,s)|s.kind==2);
    let (table,_)=tables.next().ok_or("missing symbol table")?;
    if tables.next().is_some(){return Err("multiple symbol tables");}
    let syms=symbols(&secs,table)?;
    Ok(SegmentedInput{sections:secs,parts,part_lookup,table,symbols:syms})
}

fn place_segment(cursor:usize,origin:u64,size:usize,align:usize)->Result<(usize,usize),&'static str>{
    let address=origin.checked_add(cursor as u64).ok_or("segment address overflow")?;
    let pad=((align as u64-address%align as u64)%align as u64) as usize;
    let start=cursor.checked_add(pad).ok_or("segment size overflow")?;
    let end=start.checked_add(size).ok_or("segment size overflow")?;
    if end>2*1024*1024{return Err("segment size limit");}
    Ok((start,end))
}

/// Explicit manifest, ordered input, bounded static linker. Only function
/// and ordinary data exports in placed sections are supported. No implicit
/// symbol search, weak/common definitions, dynamic GOT/TLS, or sandbox.
/// Static GOT slots are read-only; GOTPCRELX instructions are not relaxed.
pub fn link_segmented_objects(objects:&[&[u8]],prefix:usize,
    exports:&[(&str,usize)],imports:&[&[&str]],entry:&str)
    ->Result<SegmentedObject,&'static str>
{
    use std::collections::{BTreeMap,BTreeSet};
    if objects.is_empty() || objects.len()>64 || imports.len()!=objects.len() ||
        exports.len()>4096 || prefix==0 || prefix>4096 || entry.is_empty() || entry.len()>1024 {
        return Err("invalid link manifest");
    }
    let mut total=0usize;
    let mut symbol_count=0usize;
    let mut section_count=0usize;
    let mut parsed=Vec::new();
    for bytes in objects{
        total=total.checked_add(bytes.len()).ok_or("object size overflow")?;
        if total>32*1024*1024{return Err("object size limit");}
        let input=segmented_input(bytes)?;
        symbol_count+=input.symbols.len();
        section_count+=input.sections.len();
        if symbol_count>65536 || section_count>16384{return Err("link metadata limit");}
        parsed.push(input);
    }
    let code_base=crate::elf::segment_layout(1,0,0,0)?.code;
    let mut lengths=[prefix,0,0,0];
    for input in &mut parsed{
        for part in &mut input.parts{
            let slot=part.slot;
            // Non-code segments start on aligned pages; BSS follows data
            // padded to the largest BSS alignment.
            let origin=if slot==0{code_base}else{0};
            let (start,end)=place_segment(lengths[slot],origin,part.size,part.align)?;
            part.offset=start;
            lengths[slot]=end;
        }
    }
    // Collect and validate relocation records before choosing final addresses,
    // since every referenced GOT slot changes the read-only segment size.
    let mut all_records=Vec::with_capacity(parsed.len());
    let mut got_symbols=BTreeSet::new();
    let mut relocation_count=0usize;
    for (owner,p) in parsed.iter().enumerate(){
        let mut records:Vec<Vec<Relocation>>=(0..p.parts.len()).map(|_|Vec::new()).collect();
        for (i,s) in p.sections.iter().enumerate(){
            if s.kind!=4 && s.kind!=9{continue;}
            if s.kind!=4 || s.link as usize!=p.table{return Err("unsupported relocation table");}
            let target=s.info as usize;
            let part=p.part_lookup.get(target).copied().flatten().ok_or("unsupported relocation target")?;
            if p.parts[part].slot==3{return Err("unsupported BSS relocation target");}
            relocation_count=relocation_count.checked_add(s.data.len()/24).ok_or("relocation limit")?;
            if relocation_count>65536{return Err("relocation limit");}
            let rels=relocations_with_count(&p.sections,i,p.symbols.len(),true)?;
            for r in &rels{
                if matches!(r.kind,9|41|42){
                    got_symbols.insert((owner,r.symbol));
                    if got_symbols.len()>65536{return Err("GOT slot limit");}
                }
            }
            records[part].extend(rels);
        }
        all_records.push(records);
    }
    let got_start=if got_symbols.is_empty(){lengths[1]}else{
        let (start,end)=place_segment(lengths[1],0,got_symbols.len()*8,8)?;
        lengths[1]=end;
        start
    };
    let bss_align=parsed.iter().flat_map(|p|p.parts.iter())
        .filter(|p|p.slot==3).map(|p|p.align).max().unwrap_or(1);
    let (_,padded_data)=place_segment(lengths[2],0,0,bss_align)?;
    lengths[2]=padded_data;
    let layout=crate::elf::segment_layout(lengths[0],lengths[1],lengths[2],lengths[3])?;
    let origins=[layout.code,layout.rodata,layout.data,layout.bss];
    let mut addresses=Vec::with_capacity(parsed.len());
    for input in &parsed{
        let mut locations=vec![None;input.sections.len()];
        for part in &input.parts{
            locations[part.section]=Some((origins[part.slot]+part.offset as u64,part.size));
        }
        let mut values=Vec::with_capacity(input.symbols.len());
        for s in &input.symbols{
            let address=if let Some((base,size))=locations.get(s.section as usize).copied().flatten(){
                if !matches!(s.info&15,0..=3){return Err("unsupported placed symbol type");}
                if s.value.checked_add(s.size).ok_or("symbol extent overflow")?>size as u64{
                    return Err("symbol outside segment");
                }
                Some(base.checked_add(s.value).ok_or("symbol address overflow")?)
            }else{None};
            values.push(address);
        }
        addresses.push(values);
    }
    // Resolve only explicitly selected, unique global definitions.
    let mut public:BTreeMap<&str,(usize,u64,u8)>=BTreeMap::new();
    for &(name,owner) in exports{
        if name.is_empty() || name.len()>1024{return Err("invalid export name");}
        let p=parsed.get(owner).ok_or("invalid export owner")?;
        let mut defs=p.symbols.iter().enumerate().filter(|(_,s)|
            s.name==name && matches!(s.info,0x11|0x12) && s.size!=0 && s.section!=0);
        let (index,s)=defs.next().ok_or("missing export")?;
        if defs.next().is_some(){return Err("ambiguous export");}
        let part=p.part_lookup.get(s.section as usize).copied().flatten().ok_or("unsupported export section")?;
        let slot=p.parts[part].slot;
        let kind=s.info&15;
        if (kind==2)!=(slot==0){return Err("export type mismatch");}
        let address=addresses[owner][index].ok_or("unplaced export")?;
        if public.insert(name,(owner,address,kind)).is_some(){return Err("duplicate export");}
    }
    let &(_,entry_address,entry_kind)=public.get(entry).ok_or("missing function entry")?;
    if entry_kind!=2{return Err("entry is not a function");}
    for (owner,p) in parsed.iter().enumerate(){
        if imports[owner].len()>4096{return Err("import limit");}
        let mut allowed=BTreeSet::new();
        for &name in imports[owner]{
            if !allowed.insert(name){return Err("duplicate import");}
            let &(provider,_,_)=public.get(name).ok_or("unknown import")?;
            if owner==provider{return Err("self import");}
        }
        for (index,s) in p.symbols.iter().enumerate(){
            if s.section!=0 || s.info>>4!=1 || !allowed.contains(s.name){continue;}
            let &(_,address,kind)=public.get(s.name).ok_or("unknown import")?;
            if s.info&15!=0 && s.info&15!=kind{return Err("import type mismatch");}
            addresses[owner][index]=Some(address);
        }
    }
    let mut images=[vec![0xcc;lengths[0]],vec![0;lengths[1]],vec![0;lengths[2]]];
    let mut got_rewrites=BTreeMap::new();
    for (index,(owner,symbol)) in got_symbols.into_iter().enumerate(){
        let value=addresses[owner][symbol as usize].ok_or("unresolved GOT symbol")?;
        let offset=got_start+index*8;
        images[1][offset..offset+8].copy_from_slice(&value.to_le_bytes());
        let synthetic=u32::try_from(addresses[owner].len()).map_err(|_|"GOT symbol limit")?;
        addresses[owner].push(Some(layout.rodata+offset as u64));
        got_rewrites.insert((owner,symbol),synthetic);
    }
    for (owner,p) in parsed.iter().enumerate(){
        let records=&mut all_records[owner];
        for rels in records.iter_mut(){
            for r in rels{
                let sym=&p.symbols[r.symbol as usize];
                if r.kind==4 && sym.section==0 &&
                    public.get(sym.name).is_some_and(|&(_,_,kind)|kind!=2){
                    return Err("call import is not a function");
                }
                if matches!(r.kind,9|41|42){
                    // GOTPCREL(X) = address of GOT slot + A - P. Keep the
                    // instruction as emitted; don't perform relaxation.
                    r.symbol=*got_rewrites.get(&(owner,r.symbol)).ok_or("missing GOT slot")?;
                    r.kind=2;
                }
            }
        }
        for (index,part) in p.parts.iter().enumerate(){
            let slot=part.slot;
            if slot==3{continue;}
            let offset=part.offset;
            let linked=apply_relocations(p.sections[part.section].data,origins[slot]+offset as u64,
                &records[index],&addresses[owner])?;
            images[slot][offset..offset+part.size].copy_from_slice(&linked);
        }
    }
    let [code,rodata,data]=images;
    Ok(SegmentedObject{code,rodata,data,bss:lengths[3],entry:entry_address})
}

/// Select regular archive members in manifest order; no filesystem extraction.
pub fn link_segmented_archive(bytes:&[u8],selection:&[&str],prefix:usize,
    exports:&[(&str,usize)],imports:&[&[&str]],entry:&str)
    ->Result<SegmentedObject,&'static str>
{
    if selection.is_empty() || selection.len()>64{return Err("archive selection limit");}
    let members=archive_members(bytes)?;
    let mut seen=std::collections::BTreeSet::new();
    let mut objects=Vec::new();
    for &name in selection{
        if !seen.insert(name){return Err("duplicate selected member");}
        objects.push(*members.get(name).ok_or("missing archive member")?);
    }
    link_segmented_objects(&objects,prefix,exports,imports,entry)
}
