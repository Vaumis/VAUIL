//! Experimental Linux host C-ABI bridge for explicitly trusted shared objects.
//! Loading a library runs native constructors and may load dependencies; the
//! manifest is an API boundary, not process isolation or code authentication.
use std::{collections::BTreeMap,ffi::{c_char,c_int,c_void,CStr,CString},
    marker::PhantomData,os::unix::ffi::OsStrExt,path::{Path,PathBuf},ptr::NonNull,rc::Rc};

const RTLD_NOW:c_int=2;
const RTLD_LOCAL:c_int=0;
#[repr(C)]
struct DlInfo {
    filename:*const c_char,
    base:*mut c_void,
    symbol:*const c_char,
    address:*mut c_void,
}
#[link(name="dl")]
extern "C" {
    fn dlopen(filename:*const c_char,flags:c_int)->*mut c_void;
    fn dlsym(handle:*mut c_void,symbol:*const c_char)->*mut c_void;
    fn dlclose(handle:*mut c_void)->c_int;
    fn dlerror()->*const c_char;
    fn dladdr(address:*const c_void,info:*mut DlInfo)->c_int;
}

#[derive(Debug,PartialEq,Eq)]
pub enum SharedError {
    InvalidPath,
    Path(std::io::ErrorKind),
    InvalidManifest,
    OpenFailed(String),
    SymbolUnavailable(String),
    ForeignDefinition,
    UndeclaredSymbol,
    ArityMismatch,
}

fn loader_error()->Option<String>{
    let ptr=unsafe{dlerror()};
    if ptr.is_null(){None}else{
        // dlerror storage is thread-local and may be overwritten by another
        // loader call; copy its current contents immediately.
        Some(unsafe{CStr::from_ptr(ptr)}.to_string_lossy().chars().take(1024).collect())
    }
}

pub struct SharedLibrary {
    handle:NonNull<c_void>,
    symbols:BTreeMap<String,(usize,NonNull<c_void>)>,
    // Conservative thread-affinity: no Send/Sync claim about foreign code.
    _thread:PhantomData<Rc<()>>,
}
pub struct I64Function<'a>{
    pointer:NonNull<c_void>,
    arity:usize,
    _library:PhantomData<&'a SharedLibrary>,
}

impl SharedLibrary{
    /// Load a trusted file by absolute path, eagerly resolving an explicit
    /// manifest. Dependency definitions cannot satisfy selected symbols.
    ///
    /// # Safety
    /// The caller must trust the file, its dependencies and initialization
    /// and finalization code, and keep its filesystem location trusted.
    /// File identity is not cryptographically pinned and the host loader may
    /// consult its environment when loading dependencies. This is not a sandbox.
    pub unsafe fn open(path:&Path,manifest:&[(&str,usize)])->Result<Self,SharedError>{
        if !path.is_absolute() || path.as_os_str().as_bytes().len()>4096{
            return Err(SharedError::InvalidPath);
        }
        if manifest.is_empty() || manifest.len()>64{
            return Err(SharedError::InvalidManifest);
        }
        let mut names=BTreeMap::new();
        for &(name,arity) in manifest{
            if arity>8 || crate::abi::validate_symbol(name).is_err() ||
                names.insert(name,arity).is_some(){
                return Err(SharedError::InvalidManifest);
            }
        }
        let real=std::fs::canonicalize(path).map_err(|e|SharedError::Path(e.kind()))?;
        if !std::fs::metadata(&real).map_err(|e|SharedError::Path(e.kind()))?.is_file(){
            return Err(SharedError::InvalidPath);
        }
        let cpath=CString::new(real.as_os_str().as_bytes()).map_err(|_|SharedError::InvalidPath)?;
        let _=loader_error();
        let raw=unsafe{dlopen(cpath.as_ptr(),RTLD_NOW|RTLD_LOCAL)};
        let handle=NonNull::new(raw).ok_or_else(||SharedError::OpenFailed(
            loader_error().unwrap_or_else(||"dlopen returned null".into())))?;
        let mut library=Self{handle,symbols:BTreeMap::new(),_thread:PhantomData};
        for (name,arity) in names{
            let cname=CString::new(name).map_err(|_|SharedError::InvalidManifest)?;
            let _=loader_error();
            let raw=unsafe{dlsym(handle.as_ptr(),cname.as_ptr())};
            if let Some(error)=loader_error(){
                return Err(SharedError::SymbolUnavailable(error));
            }
            let pointer=NonNull::new(raw).ok_or_else(||SharedError::SymbolUnavailable(name.into()))?;
            // dlsym(handle, ...) can resolve dependencies too; require the
            // reported defining file to be the exact selected canonical path.
            let mut info=DlInfo{filename:std::ptr::null(),base:std::ptr::null_mut(),
                symbol:std::ptr::null(),address:std::ptr::null_mut()};
            if unsafe{dladdr(pointer.as_ptr(),&mut info)}==0 || info.filename.is_null(){
                return Err(SharedError::ForeignDefinition);
            }
            let reported=unsafe{CStr::from_ptr(info.filename)}.to_bytes();
            let reported=PathBuf::from(std::ffi::OsStr::from_bytes(reported));
            let defining=std::fs::canonicalize(reported).map_err(|_|SharedError::ForeignDefinition)?;
            if defining!=real{return Err(SharedError::ForeignDefinition);}
            library.symbols.insert(name.into(),(arity,pointer));
        }
        Ok(library)
    }

    /// Borrow a resolved manifest function. It cannot outlive this handle.
    pub fn function(&self,name:&str)->Result<I64Function<'_>,SharedError>{
        let &(arity,pointer)=self.symbols.get(name).ok_or(SharedError::UndeclaredSymbol)?;
        Ok(I64Function{pointer,arity,_library:PhantomData})
    }
}
impl Drop for SharedLibrary{
    fn drop(&mut self){
        // The unsafe open contract includes trusted finalizers. Drop cannot
        // report a failed dlclose and never exposes a raw callable pointer.
        let _=unsafe{dlclose(self.handle.as_ptr())};
    }
}

impl I64Function<'_>{
    /// Call the resolved symbol with zero to eight signed 64-bit arguments.
    /// No lookup or allocation on the successful call path.
    ///
    /// # Safety
    /// The caller must establish that the symbol really is a non-variadic
    /// extern "C" function taking exactly these int64_t arguments and
    /// returning int64_t. It must uphold native ABI, not unwind into Rust,
    /// and respect all foreign-code invariants. Manifest arity is not proof
    /// of the exported symbol's actual signature.
    pub unsafe fn call(&self,args:&[i64])->Result<i64,SharedError>{
        if args.len()!=self.arity{return Err(SharedError::ArityMismatch);}
        let p=self.pointer.as_ptr();
        let value=unsafe{match args{
            []=>std::mem::transmute::<_,unsafe extern "C" fn()->i64>(p)(),
            [a]=>std::mem::transmute::<_,unsafe extern "C" fn(i64)->i64>(p)(*a),
            [a,b]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64)->i64>(p)(*a,*b),
            [a,b,c]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64)->i64>(p)(*a,*b,*c),
            [a,b,c,d]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64,i64)->i64>(p)(*a,*b,*c,*d),
            [a,b,c,d,e]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64,i64,i64)->i64>(p)(*a,*b,*c,*d,*e),
            [a,b,c,d,e,f]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64,i64,i64,i64)->i64>(p)(*a,*b,*c,*d,*e,*f),
            [a,b,c,d,e,f,g]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64,i64,i64,i64,i64)->i64>(p)(*a,*b,*c,*d,*e,*f,*g),
            [a,b,c,d,e,f,g,h]=>std::mem::transmute::<_,unsafe extern "C" fn(i64,i64,i64,i64,i64,i64,i64,i64)->i64>(p)(*a,*b,*c,*d,*e,*f,*g,*h),
            _=>return Err(SharedError::ArityMismatch),
        }};
        Ok(value)
    }
}

#[test]
fn shared_manifest_preflight(){
    let path=Path::new("/not/a/vauil/library.so");
    assert!(matches!(unsafe{SharedLibrary::open(Path::new("relative.so"),&[("f",0)])},Err(SharedError::InvalidPath)));
    for manifest in [&[][..],&[("f",9)][..],&[("f",0),("f",1)][..],&[("bad/name",0)][..]]{
        assert!(matches!(unsafe{SharedLibrary::open(path,manifest)},Err(SharedError::InvalidManifest)));
    }
}
