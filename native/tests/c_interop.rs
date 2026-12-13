#![cfg(all(target_os="linux",target_arch="x86_64"))]
use std::{collections::BTreeMap,fs,os::unix::fs::PermissionsExt,process::Command};
use vauil_native::{object,elf};
// Avoid concurrent subprocess creation inheriting an open executable descriptor.
static EXEC_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());
#[test]
fn link_real_c_object(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let source=dir.join("fixture.c");
    let obj=dir.join("fixture.o");
    fs::write(&source,"extern long callee(long); long fixture(long x) { return callee(x) + 2; }").unwrap();
    let status=Command::new("cc").args(["-c","-O0","-fno-pic","-fno-pie","-fno-stack-protector","-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"]).arg(&source).arg("-o").arg(&obj).status().expect("C compiler required for development fixture");
    assert!(status.success());
    let bytes=fs::read(obj).unwrap();
    let sections=object::sections(&bytes).unwrap();
    let target=sections.iter().position(|s|s.name==".text").unwrap();
    let table=sections.iter().position(|s|s.kind==2).unwrap();
    let syms=object::symbols(&sections,table).unwrap();
    let entry=syms.iter().find(|s|s.name=="fixture" && s.section as usize==target).unwrap().value;
    assert!(entry<sections[target].data.len() as u64);
    // Linux entry: mov edi,40; call fixture; exit with return value.
    let mut code=vec![0xbf,40,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    let base=0x400078u64+code.len() as u64;
    let callee=base+sections[target].data.len() as u64;
    let mut bases=vec![None;sections.len()];bases[target]=Some(base);
    let mut imports=BTreeMap::new();
    assert!(object::link_section(&sections,target,&bases,&imports).is_err());
    imports.insert("callee".to_string(),callee);
    let linked=object::link_section(&sections,target,&bases,&imports).unwrap();
    let delta=i32::try_from(code.len() as u64+entry-10).unwrap();
    code[6..10].copy_from_slice(&delta.to_le_bytes());
    code.extend(linked);
    // callee: mov rax,rdi; ret
    code.extend([0x48,0x89,0xf8,0xc3]);
    let executable=dir.join("fixture");
    fs::write(&executable,elf::executable(&code).unwrap()).unwrap();
    fs::set_permissions(&executable,fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(Command::new(executable).status().unwrap().code(),Some(42));
}

#[test]
fn link_two_c_objects(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-multi-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let mut objects=Vec::new();
    for (name,src) in [
        ("caller","extern long callee(long); long fixture(long x){return callee(x)+2;}"),
        ("callee","long callee(long x){return x*2;}")
    ]{
        let source=dir.join(format!("{name}.c"));
        let obj=dir.join(format!("{name}.o"));
        fs::write(&source,src).unwrap();
        assert!(Command::new("cc").args(["-c","-O2","-fno-pic","-fno-pie","-fno-stack-protector","-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"]).arg(&source).arg("-o").arg(&obj).status().unwrap().success());
        objects.push(fs::read(obj).unwrap());
    }
    let inputs=[objects[0].as_slice(),objects[1].as_slice()];
    let exports=[("fixture",0),("callee",1)];
    let imports:&[&[&str]]=&[&["callee"],&[]];
    let mut code=vec![0xbf,20,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    let base=0x400078+code.len() as u64;
    assert!(object::link_text_objects(&inputs,base,&exports,&[&[],&[]]).is_err());
    assert!(object::link_text_objects(&inputs,base,&[("fixture",0),("fixture",0)],imports).is_err());
    let (body,addresses)=object::link_text_objects(&inputs,base,&exports,imports).unwrap();
    assert_eq!(object::link_text_objects(&inputs,base,&exports,imports).unwrap(),(body.clone(),addresses.clone()));
    // Build an actual static archive as a development fixture. VAUIL reads it
    // directly and must produce the same image without invoking ar or ld.
    let archive=dir.join("libfixture.a");
    assert!(Command::new("ar").arg("rcs").arg(&archive).arg(dir.join("caller.o")).arg(dir.join("callee.o")).status().unwrap().success());
    let bytes=fs::read(archive).unwrap();
    let selection=["caller.o","callee.o"];
    let (archive_body,archive_addresses)=object::link_archive_text(&bytes,&selection,base,&exports,imports).unwrap();
    assert_eq!(archive_body,body);
    assert_eq!(archive_addresses,addresses);
    assert!(object::link_archive_text(&bytes,&["caller.o","caller.o"],base,&exports,imports).is_err());
    assert!(object::link_archive_text(&bytes,&selection,base,&exports,&[&[],&[]]).is_err());
    let delta=i32::try_from(archive_addresses["fixture"]-0x400078-10).unwrap();
    code[6..10].copy_from_slice(&delta.to_le_bytes());
    code.extend(archive_body);
    let path=dir.join("linked");
    fs::write(&path,elf::executable(&code).unwrap()).unwrap();
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(Command::new(path).status().unwrap().code(),Some(42));
}

#[test]
fn link_real_c_readonly_data(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-rodata-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let source=dir.join("fixture.c");
    let obj=dir.join("fixture.o");
    fs::write(&source,"static const long values[]={19,23}; long fixture(long x){return values[x]+values[x+1];}").unwrap();
    assert!(Command::new("cc").args(["-c","-O2","-fPIC","-fno-stack-protector",
        "-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"])
        .arg(source).arg("-o").arg(&obj).status().unwrap().success());
    let bytes=fs::read(obj).unwrap();
    let secs=object::sections(&bytes).unwrap();
    let text=secs.iter().position(|s|s.name==".text").unwrap();
    let ro=secs.iter().position(|s|s.name==".rodata").unwrap();
    let table=secs.iter().position(|s|s.kind==2).unwrap();
    let symbols=object::symbols(&secs,table).unwrap();
    let entry=symbols.iter().find(|s|s.name=="fixture" && s.section as usize==text).unwrap().value;
    assert!(entry<secs[text].data.len() as u64);
    let mut code=vec![0xbf,0,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    code.resize(32,0xcc);
    let layout=elf::segment_layout(code.len()+secs[text].data.len(),secs[ro].data.len(),0,0).unwrap();
    let text_base=layout.code+code.len() as u64;
    assert!(object::link_readonly_object(&bytes,text_base,text_base).is_err());
    assert!(object::link_readonly_object(&bytes,text_base+1,layout.rodata).is_err());
    let (linked,constants)=object::link_readonly_object(&bytes,text_base,layout.rodata).unwrap();
    let delta=i32::try_from(text_base+entry-layout.code-10).unwrap();
    code[6..10].copy_from_slice(&delta.to_le_bytes());
    code.extend(linked);
    let path=dir.join("linked");
    fs::write(&path,elf::segmented_executable(&code,&constants,&[],0).unwrap()).unwrap();
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(Command::new(path).status().unwrap().code(),Some(42));
}

#[test]
fn link_real_c_writable_data(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-data-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    for (name,src,expected,initialized) in [
        ("mixed","static long value=19; static long zero; static const long values[]={23,99}; long fixture(long x){value+=values[x]; zero+=value; return zero;}",107,true),
        ("bss","static volatile long zero; long fixture(long x){zero+=x+21; return zero;}",42,false)
    ] {
        let source=dir.join(format!("{name}.c"));
        let obj=dir.join(format!("{name}.o"));
        fs::write(&source,src).unwrap();
        assert!(Command::new("cc").args(["-c","-O2","-fPIC","-fno-stack-protector",
            "-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"])
            .arg(source).arg("-o").arg(&obj).status().unwrap().success());
        let bytes=fs::read(obj).unwrap();
        // Invoke the same function twice: mutable state and BSS must persist
        // across calls. Exit with the second result.
        let mut stub=vec![0xbf,0,0,0,0,0xe8,0,0,0,0,
            0xbf,0,0,0,0,0xe8,0,0,0,0,
            0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
        let mut linked=object::link_segmented_object(&bytes,stub.len(),"fixture").unwrap();
        assert_eq!(object::link_segmented_object(&bytes,stub.len(),"fixture").unwrap(),linked);
        assert!(object::link_segmented_object(&bytes,stub.len(),"missing").is_err());
        assert!(object::link_segmented_object(&bytes,0,"fixture").is_err());
        assert_eq!(linked.bss,8);
        if initialized {assert_eq!(&linked.data[..8],&19i64.to_le_bytes());}
        else {assert!(linked.data.is_empty());}
        let layout=elf::segment_layout(linked.code.len(),linked.rodata.len(),linked.data.len(),linked.bss).unwrap();
        for offset in [6usize,16] {
            let delta=i32::try_from(linked.entry as i64-(layout.code+offset as u64+4) as i64).unwrap();
            stub[offset..offset+4].copy_from_slice(&delta.to_le_bytes());
        }
        linked.code[..stub.len()].copy_from_slice(&stub);
        let path=dir.join(name);
        fs::write(&path,elf::segmented_executable(&linked.code,&linked.rodata,&linked.data,linked.bss).unwrap()).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(Command::new(path).status().unwrap().code(),Some(expected));
    }
}

#[test]
fn link_real_c_data_pointer(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-pointer-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    for (name,src) in [
        ("pointer","static long value=42; static long *volatile pointer=&value; long fixture(long x){return *pointer+x;}"),
        ("unresolved","extern long missing(long); long fixture(long x){return missing(x)+1;}")
    ] {
        let source=dir.join(format!("{name}.c"));
        let obj=dir.join(format!("{name}.o"));
        fs::write(&source,src).unwrap();
        assert!(Command::new("cc").args(["-c","-O2","-fno-pic","-fno-pie","-fno-stack-protector",
            "-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"])
            .arg(source).arg("-o").arg(&obj).status().unwrap().success());
        let bytes=fs::read(obj).unwrap();
        if name=="unresolved" {
            assert_eq!(object::link_segmented_object(&bytes,32,"fixture").unwrap_err(),"unresolved symbol");
            continue;
        }
        let secs=object::sections(&bytes).unwrap();
        let data_index=secs.iter().position(|s|s.name==".data").unwrap();
        let rela=secs.iter().position(|s|s.kind==4 && s.info as usize==data_index).unwrap();
        assert!(object::relocations(&secs,rela).unwrap().iter().any(|r|r.kind==1));
        let mut stub=vec![0xbf,0,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
        let mut image=object::link_segmented_object(&bytes,stub.len(),"fixture").unwrap();
        let layout=elf::segment_layout(image.code.len(),image.rodata.len(),image.data.len(),image.bss).unwrap();
        let delta=i32::try_from(image.entry-layout.code-10).unwrap();
        stub[6..10].copy_from_slice(&delta.to_le_bytes());
        image.code[..stub.len()].copy_from_slice(&stub);
        let path=dir.join("linked");
        fs::write(&path,elf::segmented_executable(&image.code,&image.rodata,&image.data,image.bss).unwrap()).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(Command::new(path).status().unwrap().code(),Some(42));
    }
}

#[test]
fn link_segmented_c_archive(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-segmented-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let mut objects=Vec::new();
    for (name,src) in [
        ("caller","extern long step(long); extern long shared; static long *volatile ptr=&shared; long fixture(long x){return step(x)+*ptr;}"),
        ("callee","long shared=10; static long state; long step(long x){state+=x; shared+=state; return shared;}")
    ]{
        let source=dir.join(format!("{name}.c"));
        let obj=dir.join(format!("{name}.o"));
        fs::write(&source,src).unwrap();
        assert!(Command::new("cc").args(["-c","-O2","-fno-pic","-fno-pie","-fno-stack-protector",
            "-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"])
            .arg(source).arg("-o").arg(&obj).status().unwrap().success());
        objects.push(fs::read(obj).unwrap());
    }
    let inputs=[objects[0].as_slice(),objects[1].as_slice()];
    let exports=[("fixture",0),("step",1),("shared",1)];
    let imports:&[&[&str]]=&[&["step","shared"],&[]];
    let mut stub=vec![0xbf,11,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    let prefix=stub.len();
    assert!(object::link_segmented_objects(&inputs,prefix,&exports,&[&["step"],&[]],"fixture").is_err());
    assert!(object::link_segmented_objects(&inputs,prefix,&exports,&[&["shared"],&[]],"fixture").is_err());
    assert!(object::link_segmented_objects(&inputs,prefix,&exports,&[&["step","shared","shared"],&[]],"fixture").is_err());
    assert!(object::link_segmented_objects(&inputs,prefix,&[("fixture",0),("step",1),("step",1)],imports,"fixture").is_err());
    assert!(object::link_segmented_objects(&inputs,prefix,&exports,imports,"shared").is_err());
    let direct=object::link_segmented_objects(&inputs,prefix,&exports,imports,"fixture").unwrap();
    assert_eq!(object::link_segmented_objects(&inputs,prefix,&exports,imports,"fixture").unwrap(),direct);
    assert_eq!(direct.bss,8);
    let archive=dir.join("libfixture.a");
    assert!(Command::new("ar").arg("rcs").arg(&archive)
        .arg(dir.join("caller.o")).arg(dir.join("callee.o")).status().unwrap().success());
    let bytes=fs::read(archive).unwrap();
    assert!(object::link_segmented_archive(&bytes,&["caller.o","caller.o"],prefix,&exports,imports,"fixture").is_err());
    let mut image=object::link_segmented_archive(&bytes,&["caller.o","callee.o"],prefix,&exports,imports,"fixture").unwrap();
    assert_eq!(image,direct);
    let layout=elf::segment_layout(image.code.len(),image.rodata.len(),image.data.len(),image.bss).unwrap();
    let delta=i32::try_from(image.entry-layout.code-10).unwrap();
    stub[6..10].copy_from_slice(&delta.to_le_bytes());
    image.code[..prefix].copy_from_slice(&stub);
    let path=dir.join("linked");
    fs::write(&path,elf::segmented_executable(&image.code,&image.rodata,&image.data,image.bss).unwrap()).unwrap();
    fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(Command::new(path).status().unwrap().code(),Some(42));
}

#[test]
fn link_split_c_sections(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let dir=std::env::temp_dir().join(format!("vauil-c-split-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let mut objects=Vec::new();
    for (name,src,pic) in [
        ("caller","extern long shared; extern long zero; extern const long delta; __attribute__((noinline)) static long helper(long x){shared+=delta+x;zero+=shared;return zero;} long fixture(long x){return helper(x);}",false),
        ("data","long shared=19; long zero; const long delta=23;",false),
        ("strings","static const char *volatile text=\"VAUIL\"; long fixture(long x){return text[x]-44;}",true)
    ]{
        let source=dir.join(format!("{name}.c"));
        let obj=dir.join(format!("{name}.o"));
        fs::write(&source,src).unwrap();
        let mut cc=Command::new("cc");
        cc.args(["-c","-O2","-ffunction-sections","-fdata-sections","-fno-stack-protector",
            "-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"]);
        if pic {cc.arg("-fPIC");}else{cc.args(["-fno-pic","-fno-pie"]);}
        assert!(cc.arg(source).arg("-o").arg(&obj).status().unwrap().success());
        objects.push(fs::read(obj).unwrap());
    }
    let caller=object::sections(&objects[0]).unwrap();
    assert!(caller.iter().filter(|s|s.name.starts_with(".text.") && !s.data.is_empty()).count()>=2);
    let data=object::sections(&objects[1]).unwrap();
    assert!(!data.iter().any(|s|s.flags&6==6 && !s.data.is_empty()));
    assert!(data.iter().any(|s|s.name.starts_with(".bss.") && s.kind==8));
    let strings=object::sections(&objects[2]).unwrap();
    assert!(strings.iter().any(|s|s.name.starts_with(".rodata.") && s.flags==0x32));
    let stub=vec![0xbf,0,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
    let inputs=[objects[0].as_slice(),objects[1].as_slice()];
    let exports=[("fixture",0),("shared",1),("zero",1),("delta",1)];
    let imports:&[&[&str]]=&[&["shared","zero","delta"],&[]];
    let linked=object::link_segmented_objects(&inputs,stub.len(),&exports,imports,"fixture").unwrap();
    assert!(object::link_segmented_objects(&inputs,stub.len(),&exports,&[&["shared","delta"],&[]],"fixture").is_err());
    assert_eq!(linked.bss,8);
    let string_image=object::link_segmented_object(&objects[2],stub.len(),"fixture").unwrap();
    assert!(string_image.rodata.windows(6).any(|w|w==b"VAUIL\0"));
    for (name,mut image) in [("segments",linked),("merged_strings",string_image)]{
        let mut entry_stub=stub.clone();
        let layout=elf::segment_layout(image.code.len(),image.rodata.len(),image.data.len(),image.bss).unwrap();
        let delta=i32::try_from(image.entry-layout.code-10).unwrap();
        entry_stub[6..10].copy_from_slice(&delta.to_le_bytes());
        image.code[..entry_stub.len()].copy_from_slice(&entry_stub);
        let path=dir.join(name);
        fs::write(&path,elf::segmented_executable(&image.code,&image.rodata,&image.data,image.bss).unwrap()).unwrap();
        fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(Command::new(path).status().unwrap().code(),Some(42));
    }
}

#[test]
fn link_pic_got_and_sealed_relro(){
    let _guard=EXEC_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    use std::os::unix::process::ExitStatusExt;
    let dir=std::env::temp_dir().join(format!("vauil-c-got-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let provider=dir.join("provider.c");
    let caller=dir.join("caller.c");
    fs::write(&provider,"long value=42; long *const pointer=&value; long plus(long x){return x;}").unwrap();
    // The mismatch in const qualification is deliberate in probe: it must
    // not be possible to write the provider's sealed RELRO pointer.
    fs::write(&caller,"extern long *pointer; extern long plus(long); long fixture(long x){return plus(*pointer+x);} long probe(long x){pointer=0;return x;}").unwrap();
    let compile=|source:&std::path::Path,obj:&std::path::Path,disable_relax:bool|{
        let mut cc=Command::new("cc");
        cc.args(["-c","-O2","-fPIC","-fno-plt","-ffunction-sections","-fdata-sections",
            "-fno-stack-protector","-fno-asynchronous-unwind-tables","-fno-unwind-tables","-fcf-protection=none"]);
        if disable_relax{cc.arg("-Wa,-mrelax-relocations=no");}
        assert!(cc.arg(source).arg("-o").arg(obj).status().unwrap().success());
    };
    let provider_obj=dir.join("provider.o");
    compile(&provider,&provider_obj,false);
    let provider_bytes=fs::read(provider_obj).unwrap();
    assert!(object::sections(&provider_bytes).unwrap().iter().any(|s|s.name.starts_with(".data.rel.ro.") && s.flags==3));
    let exports=[("fixture",0),("probe",0),("pointer",1),("plus",1)];
    let imports:&[&[&str]]=&[&["pointer","plus"],&[]];
    for disable_relax in [false,true]{
        let caller_obj=dir.join(format!("caller-{disable_relax}.o"));
        compile(&caller,&caller_obj,disable_relax);
        let caller_bytes=fs::read(caller_obj).unwrap();
        let secs=object::sections(&caller_bytes).unwrap();
        let kinds:Vec<u32>=secs.iter().enumerate().filter(|(_,s)|s.kind==4)
            .flat_map(|(i,_)|object::relocations(&secs,i).unwrap().into_iter().map(|r|r.kind)).collect();
        if disable_relax{assert!(kinds.contains(&9));}
        else{assert!(kinds.contains(&41) && kinds.contains(&42));}
        let inputs=[caller_bytes.as_slice(),provider_bytes.as_slice()];
        let stub=vec![0xbf,0,0,0,0,0xe8,0,0,0,0,0x89,0xc7,0xb8,60,0,0,0,0x0f,0x05];
        assert_eq!(object::link_segmented_objects(&inputs,stub.len(),&exports,&[&["plus"],&[]],"fixture").unwrap_err(),"unresolved GOT symbol");
        for (entry,expected) in [("fixture",Some(42)),("probe",None)]{
            let mut image=object::link_segmented_objects(&inputs,stub.len(),&exports,imports,entry).unwrap();
            assert_eq!(image,object::link_segmented_objects(&inputs,stub.len(),&exports,imports,entry).unwrap());
            let layout=elf::segment_layout(image.code.len(),image.rodata.len(),image.data.len(),image.bss).unwrap();
            assert_eq!(image.rodata.len(),24);
            assert_eq!(&image.rodata[..8],&layout.data.to_le_bytes());
            assert!(image.rodata[8..].chunks_exact(8).any(|slot|slot==layout.rodata.to_le_bytes()));
            let mut entry_stub=stub.clone();
            let delta=i32::try_from(image.entry-layout.code-10).unwrap();
            entry_stub[6..10].copy_from_slice(&delta.to_le_bytes());
            image.code[..entry_stub.len()].copy_from_slice(&entry_stub);
            let path=dir.join(format!("{entry}-{disable_relax}"));
            fs::write(&path,elf::segmented_executable(&image.code,&image.rodata,&image.data,image.bss).unwrap()).unwrap();
            fs::set_permissions(&path,fs::Permissions::from_mode(0o700)).unwrap();
            let status=Command::new(path).status().unwrap();
            if let Some(code)=expected{assert_eq!(status.code(),Some(code));}
            else{assert_eq!(status.signal(),Some(11));}
        }
    }
}
