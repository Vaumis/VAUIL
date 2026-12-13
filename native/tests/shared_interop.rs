#![cfg(all(target_os="linux",target_arch="x86_64",target_env="gnu"))]
use std::{fs,process::Command};
use vauil_native::shared::{SharedLibrary,SharedError};

#[test]
fn call_real_shared_library(){
    let dir=std::env::temp_dir().join(format!("vauil-shared-{}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(dir.clone());
    let dep=dir.join("dep.c");
    let source=dir.join("fixture.c");
    let dep_so=dir.join("libvauil_dep.so");
    let so=dir.join("libfixture.so");
    fs::write(&dep,"#include <stdint.h>\nint64_t dep(int64_t x){return x+2;}").unwrap();
    fs::write(&source,r#"#include <stdint.h>
extern int64_t dep(int64_t);
int64_t zero(void){return 42;}
int64_t sum2(int64_t a,int64_t b){return a+b;}
int64_t sum8(int64_t a,int64_t b,int64_t c,int64_t d,int64_t e,int64_t f,int64_t g,int64_t h){return a+b+c+d+e+f+g+h;}
int64_t bridge(int64_t x){return dep(x);}
int64_t unlisted(void){return 99;}
"#).unwrap();
    assert!(Command::new("cc").args(["-shared","-fPIC","-O2","-Wl,-z,relro,-z,now",
        "-Wl,-soname,libvauil_dep.so"]).arg(&dep).arg("-o").arg(&dep_so).status().unwrap().success());
    assert!(Command::new("cc").args(["-shared","-fPIC","-O2","-Wl,-z,relro,-z,now"])
        .arg(&source).arg("-L").arg(&dir).args(["-lvauil_dep","-Wl,-rpath,$ORIGIN"])
        .arg("-o").arg(&so).status().unwrap().success());

    // Both files are purpose-built trusted fixtures with exact int64_t ABIs.
    let lib=unsafe{SharedLibrary::open(&so,&[("zero",0),("sum2",2),("sum8",8),("bridge",1)])}.unwrap();
    assert_eq!(unsafe{lib.function("zero").unwrap().call(&[])},Ok(42));
    let add=lib.function("sum2").unwrap();
    for i in -16..=16 {assert_eq!(unsafe{add.call(&[i,42-i])},Ok(42));}
    assert_eq!(unsafe{add.call(&[1])},Err(SharedError::ArityMismatch));
    assert_eq!(unsafe{lib.function("sum8").unwrap().call(&[1,2,3,4,5,6,7,14])},Ok(42));
    assert_eq!(unsafe{lib.function("bridge").unwrap().call(&[40])},Ok(42));
    assert!(matches!(lib.function("unlisted"),Err(SharedError::UndeclaredSymbol)));
    assert!(matches!(unsafe{SharedLibrary::open(&so,&[("missing",0)])},Err(SharedError::SymbolUnavailable(_))));
    // dlsym(handle, name) searches dependencies; the bridge checks dladdr
    // provenance and refuses a dependency's definition as our own export.
    assert!(matches!(unsafe{SharedLibrary::open(&so,&[("dep",1)])},Err(SharedError::ForeignDefinition)));
    let direct=unsafe{SharedLibrary::open(&dep_so,&[("dep",1)])}.unwrap();
    assert_eq!(unsafe{direct.function("dep").unwrap().call(&[40])},Ok(42));
    assert!(matches!(unsafe{SharedLibrary::open(&dir.join("missing.so"),&[("zero",0)])},Err(SharedError::Path(_))));
}
