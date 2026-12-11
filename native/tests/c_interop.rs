#![cfg(all(target_os="linux",target_arch="x86_64"))]
use std::{collections::BTreeMap,fs,os::unix::fs::PermissionsExt,process::Command};
use vauil_native::{object,elf};
#[test]
fn link_real_c_object(){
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
