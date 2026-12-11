//! Local-only storage inventory and transactional relocation. Never delete source data.
use serde::{Serialize,Deserialize,de::DeserializeOwned};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions,Metadata},io::{self,Read,Write},path::{Path,PathBuf},time::SystemTime};
#[cfg(windows)]use std::os::windows::{ffi::OsStrExt,fs::{MetadataExt,OpenOptionsExt}};
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::Other,s.to_owned())}
pub fn default_root()->io::Result<PathBuf>{Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or_else(||err("Không xác định được LocalAppData."))?).join("SupraAutoPackLe"))}
pub fn anchor()->io::Result<PathBuf>{Ok(default_root()?.parent().ok_or_else(||err("Sai đường dẫn mặc định."))?.to_path_buf())}
pub fn config_path()->io::Result<PathBuf>{Ok(anchor()?.join("SupraAutoPackLe.location.json"))}
pub fn global_lock_path()->io::Result<PathBuf>{Ok(anchor()?.join("SupraAutoPackLe.location.lock"))}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Location{pub root:PathBuf,#[serde(default)]pub backups:Vec<PathBuf>}
fn read_json<T:DeserializeOwned>(p:&Path)->io::Result<T>{serde_json::from_reader(File::open(p)?).map_err(io::Error::other)}
fn write_json<T:Serialize>(p:&Path,v:&T)->io::Result<()>{
    let mut t=tempfile::NamedTempFile::new_in(p.parent().ok_or_else(||err("Sai vị trí cấu hình."))?)?;
    serde_json::to_writer(t.as_file_mut(),v).map_err(io::Error::other)?;
    t.as_file_mut().sync_all()?;t.persist(p).map_err(|e|e.error)?;Ok(())
}
pub fn location()->io::Result<Location>{
    let p=config_path()?;
    match read_json::<Location>(&p){
        Ok(v)=>{if !v.root.is_absolute()||!v.root.is_dir(){return Err(err("Thư mục dữ liệu đã chuyển không còn truy cập được. Không tự tạo dữ liệu rỗng."));}Ok(v)}
        Err(e) if e.kind()==io::ErrorKind::NotFound&&!p.exists()=>Ok(Location{root:default_root()?,backups:vec![]}),
        Err(_)=>Err(err("Không đọc được cấu hình vị trí dữ liệu. Không tự quay về dữ liệu cũ.")),
    }
}
pub const GROUPS:[&str;8]=["Trình duyệt WMS","Lịch sử in tem","Lịch sử sửa kiện","Danh sách SKU","Tài khoản và xác thực","Cài đặt phần mềm","Dữ liệu phiên bản cũ","Dữ liệu khác"];
pub const ITEMS:[&str;8]=["webview2-profile","PrintHistory","carton-corrections.jsonl","sku-watch.json","","ui-theme.txt","",""];
fn category(relative:&Path)->usize{
    let first=relative.components().next().map(|c|c.as_os_str().to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match first.as_str(){
        "webview2-profile"=>0,"printhistory"=>1,"carton-corrections.jsonl"=>2,"sku-watch.json"=>3,
        "ui-theme.txt"|"browser-lock.txt"|"grid-widths.json"|"storage-size-cache.json"=>5,
        "history.jsonl"|"people.json"|"logs"|"recordings"=>6,
        s if s.starts_with("gather-")&&s.ends_with(".dpapi")=>4,_=>7
    }
}
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
pub struct Size{pub bytes:u64,pub files:u64}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Snapshot{pub root:PathBuf,pub groups:[Size;8],pub skipped:u64,pub checked_at:String}
impl Snapshot{pub fn total(&self)->Size{self.groups.iter().fold(Size::default(),|mut a,b|{a.bytes=a.bytes.saturating_add(b.bytes);a.files=a.files.saturating_add(b.files);a})}}
fn reparse(m:&Metadata)->bool{
    if m.file_type().is_symlink(){return true;}
    #[cfg(windows)]{m.file_attributes()&0x400!=0}
    #[cfg(not(windows))]{false}
}
fn metadata(p:&Path)->io::Result<Metadata>{let m=fs::symlink_metadata(p)?;if reparse(&m){return Err(err("Không xử lý liên kết hoặc điểm nối thư mục."));}Ok(m)}
fn excluded(p:&Path)->bool{p==Path::new("even-agent-v2.lock")||p==Path::new("gather-operation.lock")}
pub fn scan(root:&Path)->io::Result<Snapshot>{
    if !metadata(root)?.is_dir(){return Err(err("Thư mục dữ liệu không hợp lệ."));}
    let mut s=Snapshot{root:root.into(),groups:[Size::default();8],skipped:0,checked_at:chrono::Local::now().format("%d/%m/%Y %H:%M:%S").to_string()};
    let mut dirs=vec![root.to_path_buf()];
    while let Some(dir)=dirs.pop(){
        let entries=match fs::read_dir(&dir){Ok(v)=>v,Err(_)=>{s.skipped+=1;continue;}};
        for e in entries{let p=match e{Ok(v)=>v.path(),Err(_)=>{s.skipped+=1;continue;}};
            let m=match metadata(&p){Ok(v)=>v,Err(_)=>{s.skipped+=1;continue;}};
            if m.is_dir(){dirs.push(p);}else if m.is_file(){let g=&mut s.groups[category(p.strip_prefix(root).map_err(io::Error::other)?)];g.bytes=g.bytes.saturating_add(m.len());g.files+=1;}else{s.skipped+=1;}
        }
    }Ok(s)
}
pub fn cached(root:&Path)->Option<Snapshot>{read_json::<Snapshot>(&root.join("storage-size-cache.json")).ok().filter(|s|s.root==root)}
pub fn save_cache(s:&Snapshot)->io::Result<()>{write_json(&s.root.join("storage-size-cache.json"),s)}
pub fn size_text(n:u64)->String{if n>=1<<30{format!("{:.2} GB",n as f64/(1u64<<30) as f64)}else if n>=1<<20{format!("{:.2} MB",n as f64/(1u64<<20) as f64)}else if n>=1024{format!("{:.2} KB",n as f64/1024.0)}else{format!("{n} B")}}
#[derive(Debug,PartialEq,Eq)]
struct Entry{relative:PathBuf,dir:bool,len:u64,modified:Option<SystemTime>}
fn manifest(root:&Path)->io::Result<Vec<Entry>>{
    let mut dirs=vec![root.to_path_buf()];let mut entries=vec![];
    while let Some(dir)=dirs.pop(){for e in fs::read_dir(dir)?{
        let p=e?.path();let relative=p.strip_prefix(root).map_err(io::Error::other)?.to_path_buf();
        if excluded(&relative){continue;}
        let m=metadata(&p)?;let is_dir=m.is_dir();if !is_dir&&!m.is_file(){return Err(err("Dữ liệu có đối tượng không được hỗ trợ."));}
        entries.push(Entry{relative,dir:is_dir,len:if is_dir{0}else{m.len()},modified:if is_dir{None}else{m.modified().ok()}});
        if is_dir{dirs.push(p);}
    }}entries.sort_by(|a,b|a.relative.cmp(&b.relative));Ok(entries)
}
fn open_source(p:&Path)->io::Result<File>{
    let mut opts=OpenOptions::new();opts.read(true);
    #[cfg(windows)]opts.share_mode(0);
    opts.open(p)
}
fn digest(p:&Path)->io::Result<[u8;32]>{
    let mut f=File::open(p)?;let mut h=Sha256::new();let mut buf=[0u8;65536];
    loop{let n=f.read(&mut buf)?;if n==0{break;}h.update(&buf[..n]);}Ok(h.finalize().into())
}
fn copy_verified(from:&Path,to:&Path,e:&Entry)->io::Result<()>{
    if e.dir{fs::create_dir(to)?;return Ok(());}
    let mut src=open_source(from)?;let m=src.metadata()?;
    if m.len()!=e.len||m.modified().ok()!=e.modified{return Err(err("Dữ liệu nguồn đang thay đổi."));}
    let mut dst=OpenOptions::new().write(true).create_new(true).open(to)?;
    let mut hash=Sha256::new();let mut buf=[0u8;65536];let mut size=0u64;
    loop{let n=src.read(&mut buf)?;if n==0{break;}dst.write_all(&buf[..n])?;hash.update(&buf[..n]);size+=n as u64;}
    dst.sync_all()?;drop(dst);
    let expected:[u8;32]=hash.finalize().into();
    if size!=e.len||digest(to)?!=expected{return Err(err("Xác minh SHA256 dữ liệu sao chép không thành công."));}Ok(())
}
fn safe_existing_path(p:&Path)->io::Result<PathBuf>{
    for a in p.ancestors(){if a.as_os_str().is_empty(){continue;}metadata(a)?;}
    let resolved=fs::canonicalize(p)?;
    #[cfg(windows)]{let text=resolved.to_string_lossy();if let Some(normal)=text.strip_prefix(r"\\?\"){if !normal.starts_with("UNC\\"){return Ok(PathBuf::from(normal));}}}
    Ok(resolved)
}
fn normalized(p:&Path)->String{
    let s=p.to_string_lossy().replace('\\',"/");
    let s=s.strip_prefix("//?/").unwrap_or(&s);
    #[cfg(windows)]{s.to_lowercase()}
    #[cfg(not(windows))]{s.to_string()}
}
fn same_or_nested(a:&Path,b:&Path)->bool{
    let a=normalized(a);let b=normalized(b);
    a==b||a.starts_with(&(b.trim_end_matches('/').to_owned()+"/"))||b.starts_with(&(a.trim_end_matches('/').to_owned()+"/"))
}
#[cfg(windows)]
mod win{
    use super::*;use std::ffi::c_void;
    #[repr(C)]struct SecurityAttributes{length:u32,descriptor:*mut c_void,inherit:i32}
    #[link(name="kernel32")]extern "system"{
        fn GetCurrentProcess()->*mut c_void;
        fn GetCurrentThread()->*mut c_void;
        fn SetThreadPriority(h:*mut c_void,priority:i32)->i32;
        fn CloseHandle(h:*mut c_void)->i32;
        fn LocalFree(h:*mut c_void)->*mut c_void;
        fn CreateDirectoryW(path:*const u16,sa:*const SecurityAttributes)->i32;
        fn GetVolumePathNameW(path:*const u16,volume:*mut u16,len:u32)->i32;
        fn GetDriveTypeW(path:*const u16)->u32;
        fn GetVolumeInformationW(path:*const u16,name:*mut u16,n:u32,serial:*mut u32,max:*mut u32,flags:*mut u32,fs:*mut u16,flen:u32)->i32;
        fn GetDiskFreeSpaceExW(path:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;
    }
    #[link(name="advapi32")]extern "system"{
        fn OpenProcessToken(process:*mut c_void,access:u32,token:*mut *mut c_void)->i32;
        fn GetTokenInformation(token:*mut c_void,class:u32,data:*mut c_void,len:u32,needed:*mut u32)->i32;
        fn ConvertSidToStringSidW(sid:*mut c_void,out:*mut *mut u16)->i32;
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s:*const u16,revision:u32,out:*mut *mut c_void,size:*mut u32)->i32;
    }
    fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
    pub fn low_priority(){unsafe{let _=SetThreadPriority(GetCurrentThread(),0x10000);}}
    pub struct BrowserProcess(*mut c_void);
    #[link(name="kernel32")]extern "system"{fn OpenProcess(access:u32,inherit:i32,pid:u32)->*mut c_void;fn WaitForSingleObject(h:*mut c_void,ms:u32)->u32;}
    impl BrowserProcess{
        pub fn open(pid:u32)->io::Result<Self>{let h=unsafe{OpenProcess(0x00100000,0,pid)};if h.is_null(){return Err(io::Error::last_os_error());}Ok(Self(h))}
        pub fn exited(&self)->io::Result<bool>{match unsafe{WaitForSingleObject(self.0,0)}{0=>Ok(true),258=>Ok(false),_=>Err(io::Error::last_os_error())}}
    }
    impl Drop for BrowserProcess{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}

    pub fn free(p:&Path)->io::Result<u64>{let mut available=0;unsafe{if GetDiskFreeSpaceExW(wide(p).as_ptr(),&mut available,std::ptr::null_mut(),std::ptr::null_mut())==0{return Err(io::Error::last_os_error());}}Ok(available)}
    pub fn local_ntfs(p:&Path)->io::Result<()>{
        let mut volume=[0u16;32768];let mut name=[0u16;32];
        unsafe{
            if GetVolumePathNameW(wide(p).as_ptr(),volume.as_mut_ptr(),volume.len() as u32)==0||GetDriveTypeW(volume.as_ptr())!=3{return Err(err("Chỉ hỗ trợ ổ đĩa cố định trên máy."));}
            if GetVolumeInformationW(volume.as_ptr(),std::ptr::null_mut(),0,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),name.as_mut_ptr(),name.len() as u32)==0{return Err(io::Error::last_os_error());}
        }
        let len=name.iter().position(|v|*v==0).unwrap_or(name.len());
        if String::from_utf16_lossy(&name[..len]).to_ascii_uppercase()!="NTFS"{return Err(err("Ổ đích phải là NTFS để bảo vệ quyền truy cập."));}Ok(())
    }
    pub fn private_dir(p:&Path)->io::Result<()>{
        unsafe{
            let mut token=std::ptr::null_mut();if OpenProcessToken(GetCurrentProcess(),8,&mut token)==0{return Err(io::Error::last_os_error());}
            let mut needed=0;GetTokenInformation(token,1,std::ptr::null_mut(),0,&mut needed);
            let mut buf=vec![0usize;(needed as usize+std::mem::size_of::<usize>()-1)/std::mem::size_of::<usize>()];
            let ok=GetTokenInformation(token,1,buf.as_mut_ptr().cast(),needed,&mut needed);CloseHandle(token);
            if ok==0||buf.is_empty(){return Err(io::Error::last_os_error());}
            let mut sid=std::ptr::null_mut();if ConvertSidToStringSidW(buf[0] as *mut c_void,&mut sid)==0{return Err(io::Error::last_os_error());}
            let mut n=0;while *sid.add(n)!=0{n+=1;}let user=String::from_utf16_lossy(std::slice::from_raw_parts(sid,n));LocalFree(sid.cast());
            let sddl:Vec<u16>=format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{user})").encode_utf16().chain(Some(0)).collect();
            let mut sd=std::ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(),1,&mut sd,std::ptr::null_mut())==0{return Err(io::Error::last_os_error());}
            let attrs=SecurityAttributes{length:std::mem::size_of::<SecurityAttributes>() as u32,descriptor:sd,inherit:0};
            let ok=CreateDirectoryW(wide(p).as_ptr(),&attrs);let result=if ok==0{Err(io::Error::last_os_error())}else{Ok(())};LocalFree(sd);result
        }
    }
}
#[cfg(windows)]pub use win::{free,low_priority,BrowserProcess};
#[cfg(not(windows))]pub fn low_priority(){}
#[cfg(windows)]fn private_dir(p:&Path)->io::Result<()>{win::private_dir(p)}
#[cfg(not(windows))]fn private_dir(p:&Path)->io::Result<()>{fs::create_dir(p)}
#[cfg(windows)]fn preflight(p:&Path,bytes:u64)->io::Result<()>{win::local_ntfs(p)?;if free(p)?<bytes.saturating_add(16*1024*1024){return Err(err("Không đủ dung lượng trống ở ổ đích."));}Ok(())}
#[cfg(not(windows))]fn preflight(_: &Path,_:u64)->io::Result<()>{Ok(())}
fn unique_sibling(parent:&Path,prefix:&str)->io::Result<PathBuf>{
    for i in 0..1000{let p=parent.join(format!("{prefix}-{}-{i}",chrono::Local::now().format("%Y%m%d-%H%M%S")));if !p.exists(){return Ok(p);}}Err(err("Không tạo được vị trí dự phòng duy nhất."))
}
fn dest_path(target:&Path)->io::Result<PathBuf>{
    if !target.is_absolute(){return Err(err("Chọn đường dẫn tuyệt đối."));}
    if target.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(err("Đường dẫn không được chứa dấu . hoặc ..."));}
    let parent=target.parent().ok_or_else(||err("Không dùng thư mục gốc của ổ đĩa."))?;
    let name=target.file_name().ok_or_else(||err("Tên thư mục đích không hợp lệ."))?;
    let base=safe_existing_path(parent)?;
    Ok(base.join(name))
}
pub fn validate_target(source:&Path,target:&Path,loc:&Location)->io::Result<PathBuf>{
    let source=safe_existing_path(source)?;let target=dest_path(target)?;
    if same_or_nested(&source,&target){return Err(err("Thư mục mới không được trùng, nằm trong hoặc chứa thư mục hiện tại."));}
    if target.exists(){
        let old=safe_existing_path(&target)?;
        if !metadata(&old)?.is_dir()||!loc.backups.iter().any(|p|normalized(p)==normalized(&old)){return Err(err("Thư mục đích đã tồn tại. Chọn tên thư mục mới; không ghi đè dữ liệu có sẵn."));}
    }
    preflight(target.parent().unwrap(),0)?;Ok(target)
}
/// Caller holds the fixed instance lock, has closed browser processes and stopped writes.
pub fn relocate(source:&Path,target:&Path,loc:&Location,config:&Path)->io::Result<Location>{
    let source=safe_existing_path(source)?;
    if normalized(&source)!=normalized(&safe_existing_path(&loc.root)?){return Err(err("Vị trí nguồn đã thay đổi."));}
    let target=validate_target(&source,target,loc)?;
    let list=manifest(&source)?;let bytes=list.iter().try_fold(0u64,|a,e|a.checked_add(e.len).ok_or_else(||err("Dung lượng vượt giới hạn.")))?;
    let parent=target.parent().unwrap();preflight(parent,bytes)?;
    let staging=unique_sibling(parent,".SupraAutoPackLe-copy")?;private_dir(&staging)?;
    let result=(||{
        for e in &list{copy_verified(&source.join(&e.relative),&staging.join(&e.relative),e)?;}
        if manifest(&source)?!=list{return Err(err("Dữ liệu nguồn đã thay đổi trong khi sao chép."));}
        let copied=manifest(&staging)?;
        if copied.iter().map(|e|(&e.relative,e.dir,e.len)).ne(list.iter().map(|e|(&e.relative,e.dir,e.len))){return Err(err("Số lượng hoặc kích thước file không khớp."));}
        let mut next=loc.clone();
        let mut previous=None;
        if target.exists(){
            // Only a known retained backup may be archived. Never delete or merge it.
            if !loc.backups.iter().any(|p|normalized(p)==normalized(&target)){return Err(err("Thư mục đích đã xuất hiện trong lúc sao chép."));}
            let archived=unique_sibling(parent,"SupraAutoPackLe-backup")?;
            #[cfg(windows)]{let mut o=OpenOptions::new();o.create(true).truncate(false).write(true).share_mode(0);let l=o.open(target.join("even-agent-v2.lock"))?;drop(l);}
            fs::rename(&target,&archived)?;
            next.backups.retain(|p|normalized(p)!=normalized(&target));next.backups.push(archived.clone());previous=Some(archived);
        }
        if let Err(e)=fs::rename(&staging,&target){if let Some(p)=previous.as_ref(){let _=fs::rename(p,&target);}return Err(e);}
        next.root=target.clone();next.backups.retain(|p|normalized(p)!=normalized(&source));next.backups.push(source.clone());
        if let Err(e)=write_json(config,&next){
            // Keep the old pointer authoritative and restore prior target if possible.
            if fs::rename(&target,&staging).is_ok(){if let Some(p)=previous.as_ref(){let _=fs::rename(p,&target);}}
            return Err(e);
        }
        Ok(next)
    })();
    if result.is_err(){// Only remove our own incomplete staging copy; never source or prior backup.
        if staging.exists(){let _=fs::remove_dir_all(&staging);}
    }result
}
#[cfg(test)]mod tests{
    use super::*;
    fn fixture(root:&Path){fs::create_dir_all(root.join("PrintHistory")).unwrap();fs::create_dir_all(root.join("webview2-profile")).unwrap();fs::write(root.join("PrintHistory/a.jsonl"),b"history").unwrap();fs::write(root.join("webview2-profile/browser"),b"profile").unwrap();fs::write(root.join("sku-watch.json"),b"[]").unwrap();fs::write(root.join("gather-session.dpapi"),b"opaque").unwrap();fs::write(root.join("gather-pending-x.lock"),b"pending").unwrap();}
    #[test]fn group_inventory_and_cache(){let d=tempfile::tempdir().unwrap();fixture(d.path());let s=scan(d.path()).unwrap();assert_eq!(s.total().files,5);assert_eq!(s.groups[0].bytes,7);assert_eq!(s.groups[1].bytes,7);assert_eq!(s.groups[4].bytes,6);save_cache(&s).unwrap();assert_eq!(cached(d.path()).unwrap().total(),s.total());}
    #[test]fn relocate_and_restore_keep_source_and_pending(){let d=tempfile::tempdir().unwrap();let a=d.path().join("old");let b=d.path().join("new");let config=d.path().join("location.json");fixture(&a);
        let loc=Location{root:a.clone(),backups:vec![]};let next=relocate(&a,&b,&loc,&config).unwrap();assert!(a.exists());assert_eq!(fs::read(b.join("gather-pending-x.lock")).unwrap(),b"pending");
        fs::write(b.join("PrintHistory/new.jsonl"),b"new").unwrap();let back=relocate(&b,&a,&next,&config).unwrap();assert_eq!(normalized(&safe_existing_path(&back.root).unwrap()),normalized(&safe_existing_path(&a).unwrap()));assert!(a.join("PrintHistory/new.jsonl").exists());assert!(b.exists());assert_eq!(back.backups.len(),2);}
    #[cfg(windows)]
    #[test]fn locked_source_is_not_moved(){
        let d=tempfile::tempdir().unwrap();let a=d.path().join("source");let b=d.path().join("target");fixture(&a);
        let l=Location{root:a.clone(),backups:vec![]};let c=d.path().join("location.json");
        let held=OpenOptions::new().read(true).share_mode(0).open(a.join("sku-watch.json")).unwrap();
        assert!(relocate(&a,&b,&l,&c).is_err());assert!(!c.exists());assert!(!b.exists());drop(held);assert_eq!(fs::read(a.join("sku-watch.json")).unwrap(),b"[]");
    }
    #[test]fn failed_config_commit_keeps_source(){
        let d=tempfile::tempdir().unwrap();let a=d.path().join("source");let b=d.path().join("target");fixture(&a);
        let l=Location{root:a.clone(),backups:vec![]};let c=d.path().join("absent/location.json");
        assert!(relocate(&a,&b,&l,&c).is_err());assert!(!b.exists());assert!(a.join("PrintHistory/a.jsonl").exists());
    }
    #[test]fn refuse_overlap_existing_and_failed_copy(){let d=tempfile::tempdir().unwrap();let a=d.path().join("old");let b=d.path().join("exists");fixture(&a);fs::create_dir(&b).unwrap();let l=Location{root:a.clone(),backups:vec![]};let c=d.path().join("location.json");assert!(relocate(&a,&b,&l,&c).is_err());assert!(relocate(&a,&a.join("nested"),&l,&c).is_err());assert!(!c.exists());assert!(a.join("sku-watch.json").exists());}
}
