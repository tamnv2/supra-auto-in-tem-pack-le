//! Current-user DPAPI wire compatibility for operator-entered account/session files.
//! No browser-profile credential access. No logging or export.
use std::{ffi::c_void,fs,io::{self,Write},path::Path,ptr,slice};
use zeroize::{Zeroize,Zeroizing};
#[repr(C)]struct Blob{len:u32,data:*mut u8}
#[link(name="crypt32")]
extern "system"{
    fn CryptProtectData(input:*const Blob,description:*const u16,entropy:*const Blob,reserved:*const c_void,prompt:*const c_void,flags:u32,output:*mut Blob)->i32;
    fn CryptUnprotectData(input:*const Blob,description:*mut *mut u16,entropy:*const Blob,reserved:*const c_void,prompt:*const c_void,flags:u32,output:*mut Blob)->i32;
}
#[link(name="kernel32")]
extern "system"{fn LocalFree(p:*mut c_void)->*mut c_void;}
const UI_FORBIDDEN:u32=1;
fn transform(input:&[u8],encrypt:bool)->io::Result<Zeroizing<Vec<u8>>>{
    let len=u32::try_from(input.len()).map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,"DPAPI input too long"))?;
    let source=Blob{len,data:input.as_ptr() as *mut u8};
    let mut output=Blob{len:0,data:ptr::null_mut()};
    let ok=unsafe{if encrypt{CryptProtectData(&source,ptr::null(),ptr::null(),ptr::null(),ptr::null(),UI_FORBIDDEN,&mut output)}
        else{CryptUnprotectData(&source,ptr::null_mut(),ptr::null(),ptr::null(),ptr::null(),UI_FORBIDDEN,&mut output)}};
    if ok==0{return Err(io::Error::last_os_error());}
    if output.data.is_null(){return Err(io::Error::new(io::ErrorKind::InvalidData,"DPAPI empty output"));}
    let value=unsafe{let bytes=slice::from_raw_parts_mut(output.data,output.len as usize);let data=Zeroizing::new(bytes.to_vec());bytes.zeroize();LocalFree(output.data.cast());data};
    Ok(value)
}
pub fn load(path:&Path)->io::Result<Option<Zeroizing<Vec<u8>>>>{
    let encrypted=match fs::read(path){Ok(v)=>v,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
    transform(&encrypted,false).map(Some)
}
pub fn save(path:&Path,plaintext:&[u8])->io::Result<()>{
    let encrypted=transform(plaintext,true)?;
    let parent=path.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"DPAPI path has no parent"))?;
    fs::create_dir_all(parent)?;
    let mut temp=tempfile::NamedTempFile::new_in(parent)?;
    temp.as_file_mut().write_all(&encrypted)?;
    temp.as_file_mut().sync_all()?;
    temp.persist(path).map_err(|e|e.error)?;Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn dpapi_roundtrip(){let dir=tempfile::tempdir().unwrap();let path=dir.path().join("fixture.dpapi");
        let sample=b"synthetic-only";save(&path,sample).unwrap();
        let actual=load(&path).unwrap().unwrap();assert_eq!(actual.as_slice(),sample);
        save(&path,b"replacement").unwrap();assert_eq!(load(&path).unwrap().unwrap().as_slice(),b"replacement");
    }
}
