//! Local dedicated HY1 session storage. This does not access the browser profile.
//! The transport must verify a token/warehouse before unpausing it.
use crate::{protected,workflow::valid_so};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use zeroize::{ZeroizeOnDrop,Zeroizing};
use std::{fs,io::{self,Write},os::windows::fs::OpenOptionsExt,path::{Path,PathBuf}};
fn err(message:&'static str)->io::Error {io::Error::new(io::ErrorKind::InvalidData,message)}
fn sha_hex(bytes:&[u8])->String{format!("{:X}",Sha256::digest(bytes))}
#[derive(Serialize,Deserialize,ZeroizeOnDrop)]
#[serde(rename_all="PascalCase")]
pub struct Account{pub username:String,pub password:String}
impl Account{
    fn valid(&self)->bool{!self.username.trim().is_empty()&&!self.password.is_empty()&&self.password!="********"}
}
#[derive(Serialize,Deserialize,ZeroizeOnDrop)]
#[serde(rename_all="PascalCase")]
pub struct Session{pub token:Option<String>,pub binding:Option<String>,#[zeroize(skip)]pub paused:bool}
impl Session{
    pub fn empty(paused:bool)->Self{Self{token:None,binding:None,paused}}
    fn valid(&self)->bool{self.token.as_ref().map_or(true,|t|!t.trim().is_empty()&&self.binding.as_ref().is_some_and(|v|!v.trim().is_empty()))}
}
#[derive(Clone,Copy)]
pub enum Slot{Hy1,Client}
impl Slot{fn file(self)->&'static str{match self{Self::Hy1=>"gather-account-hy1.dpapi",Self::Client=>"gather-client.dpapi"}}}
pub struct Sessions{root:PathBuf}
impl Sessions{
    pub fn new(root:PathBuf)->Self{Self{root}}
    fn session_path(&self)->PathBuf{self.root.join("gather-session.dpapi")}
    pub fn load(&self)->io::Result<Session>{
        let data=match protected::load(&self.session_path()).map_err(|_|err("Không đọc được phiên tập kết đã lưu. Không tự đăng nhập lại."))?{Some(d)=>d,None=>return Ok(Session::empty(false))};
        let s:Session=serde_json::from_slice(&data).map_err(|_|err("Không đọc được phiên tập kết đã lưu. Không tự đăng nhập lại."))?;
        if !s.valid(){return Err(err("Không đọc được phiên tập kết đã lưu. Không tự đăng nhập lại."));}Ok(s)
    }
    pub fn save(&self,state:&Session)->io::Result<()>{
        if !state.valid(){return Err(err("Phiên tập kết không hợp lệ."));}
        let data=Zeroizing::new(serde_json::to_vec(state).map_err(|_|err("Phiên tập kết không hợp lệ."))?);
        protected::save(&self.session_path(),&data)
    }
    fn read_account(&self,slot:Slot)->io::Result<Option<(Account,Zeroizing<Vec<u8>>)>>{
        let data=match protected::load(&self.root.join(slot.file()))?{Some(d)=>d,None=>return Ok(None)};
        let a:Account=serde_json::from_slice(&data).map_err(|_|err("Tài khoản tập kết không hợp lệ."))?;
        if !a.valid(){return Err(err("Tài khoản tập kết không hợp lệ."));}Ok(Some((a,data)))
    }
    pub fn account(&self,slot:Slot)->io::Result<Option<Account>>{Ok(self.read_account(slot)?.map(|(a,_)|a))}
    /// Original C# account blobs are compact JSON objects serialized in declaration order.
    /// Concatenating these exact blobs preserves existing legacy SHA256 account binding.
    /// Unexpected legacy formats fail closed at binding comparison; never silently re-login.
    pub fn binding(&self)->io::Result<String>{
        let (_,a)=self.read_account(Slot::Hy1)?.ok_or_else(||err("Chưa lưu tài khoản tập kết HY1."))?;
        let (_,b)=self.read_account(Slot::Client)?.ok_or_else(||err("Chưa có cấu hình xác thực WMS được cấp phép."))?;
        let mut bytes=Zeroizing::new(Vec::with_capacity(a.len()+b.len()+3));
        bytes.push(b'[');bytes.extend_from_slice(&a);bytes.push(b',');bytes.extend_from_slice(&b);bytes.push(b']');Ok(sha_hex(&bytes))
    }
    pub fn verify_binding(&self,state:&Session)->io::Result<()>{
        if state.token.is_some()&&state.binding.as_deref()!=Some(self.binding()?.as_str()){return Err(err("Cấu hình khác với phiên đã lưu. Hãy đăng xuất chủ động trước khi đăng nhập."));}Ok(())
    }
    pub fn lock(&self)->io::Result<fs::File>{
        fs::create_dir_all(&self.root)?;
        fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(self.root.join("gather-operation.lock")).map_err(|_|err("Một cửa sổ khác đang thực hiện tập kết."))
    }
    pub fn save_account(&self,slot:Slot,account:&Account)->io::Result<()>{
        let _lock=self.lock()?;
        if self.load()?.token.is_some(){return Err(err("Đang lưu phiên HY1. Hãy chủ động Đăng xuất trước khi thay đổi tài khoản hoặc key."));}
        if !account.valid(){return Err(err("Vui lòng nhập tên đăng nhập và mật khẩu."));}
        let data=Zeroizing::new(serde_json::to_vec(account).map_err(|_|err("Tài khoản tập kết không hợp lệ."))?);
        protected::save(&self.root.join(slot.file()),&data)
    }
    pub fn clear_account(&self,slot:Slot)->io::Result<()>{
        let _lock=self.lock()?;
        if self.load()?.token.is_some(){return Err(err("Đang lưu phiên HY1. Hãy chủ động Đăng xuất trước khi thay đổi tài khoản hoặc key."));}
        remove_if_present(&self.root.join(slot.file()))
    }
    pub fn status(&self)->&'static str{
        match self.load(){Ok(s)if s.paused=>"Đã dừng phiên · Bấm Đăng nhập để sử dụng",Ok(s)if s.token.is_some()=>"Có phiên HY1 đã lưu · Kiểm tra khi WMS yêu cầu",Ok(_)=>"Chưa có phiên tập kết HY1",Err(_)=>"Không đọc được phiên đã lưu"}
    }
    pub fn activated(&self)->bool{protected::load(&self.root.join("gather-activation.dpapi")).ok().flatten().is_some_and(|v|v.as_slice()==b"GA1")}
    pub fn activate(&self,password:&str)->io::Result<bool>{
        if !sha_hex(password.as_bytes()).eq_ignore_ascii_case("9b9fb055309372a35af53b53b52397df1538329bc71442a5d3acda49185a6fba"){return Ok(false);}
        let _lock=self.lock()?;
        protected::save(&self.root.join("gather-activation.dpapi"),b"GA1")?;Ok(true)
    }
    fn marker(&self,so:&str)->io::Result<PathBuf>{
        if !valid_so(so){return Err(err("Mã SO không hợp lệ."));}
        Ok(self.root.join(format!("gather-pending-{}.lock",sha_hex(so.as_bytes()))))
    }
    pub fn pending(&self,so:&str)->io::Result<bool>{self.marker(so)?.try_exists()}
    /// Must be called immediately before sending the non-idempotent confirmation;
    /// only remove once WMS order status has been independently read back.
    pub fn mark_pending(&self,so:&str)->io::Result<()>{
        fs::create_dir_all(&self.root)?;
        let mut f=fs::OpenOptions::new().create_new(true).write(true).share_mode(0).open(self.marker(so)?)?;
        f.write_all(&[1])?;f.sync_all()
    }
    pub fn confirm_pending(&self,so:&str)->io::Result<()>{remove_if_present(&self.marker(so)?)}
}
fn remove_if_present(path:&Path)->io::Result<()>{match fs::remove_file(path){Err(e)if e.kind()==io::ErrorKind::NotFound=>Ok(()),other=>other}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn persistent_pause_and_pending(){
        let dir=tempfile::tempdir().unwrap();let s=Sessions::new(dir.path().into());
        assert!(!s.load().unwrap().paused);s.save(&Session::empty(true)).unwrap();assert!(s.load().unwrap().paused);
        assert!(!s.pending("SO123").unwrap());s.mark_pending("SO123").unwrap();assert!(s.mark_pending("SO123").is_err());
        let next=Sessions::new(dir.path().into());assert!(next.pending("SO123").unwrap());next.confirm_pending("SO123").unwrap();assert!(!next.pending("SO123").unwrap());
    }
    #[test]fn dedicated_binding_and_active_config_lock(){
        let dir=tempfile::tempdir().unwrap();let s=Sessions::new(dir.path().into());
        let a=Account{username:"synthetic".into(),password:"test-fixture".into()};
        s.save_account(Slot::Hy1,&a).unwrap();s.save_account(Slot::Client,&a).unwrap();
        let binding=s.binding().unwrap();let state=Session{token:Some("mock-only".into()),binding:Some(binding),paused:false};
        s.verify_binding(&state).unwrap();s.save(&state).unwrap();
        assert!(s.save_account(Slot::Hy1,&a).is_err());assert!(s.clear_account(Slot::Client).is_err());
        let _lock=s.lock().unwrap();assert!(s.lock().is_err());
    }
}
