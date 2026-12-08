//! Authorized HY1 API port of v1.8.20. Run on a dedicated worker, never on the UI thread.
//! The owner-approved HY1 contract is injected at build time; no logging or external config.
use crate::session::{Sessions,Session,Slot};
use serde::Deserialize;
use serde_json::{Value,Map};
use sha2::{Sha256,Digest};
use std::{collections::HashMap,fmt,io::Read,sync::atomic::{AtomicBool,Ordering},time::Duration};
use reqwest::{blocking::Client,Url};
use zeroize::Zeroizing;
const PROFILE_HASH:&str="6fb9e7c467d8b85d44d8bd713b6f6571c0950672f456ed34066637a3734e8e20";
type Result<T>=std::result::Result<T,Failure>;
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Failure{Message(String),Rejected(String),Denied(String),Business(String),Uncertain(String),Cancelled}
impl fmt::Display for Failure{fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{match self{Self::Message(s)|Self::Rejected(s)|Self::Denied(s)|Self::Business(s)|Self::Uncertain(s)=>f.write_str(s),Self::Cancelled=>f.write_str("Đã dừng thao tác tập kết.")}}}
impl std::error::Error for Failure{}
fn fail(s:impl Into<String>)->Failure{Failure::Message(s.into())}
fn stage(e:Failure,phase:&str)->Failure{
    let label=|s:String|format!("{phase}: {s}");
    match e{Failure::Message(s)=>Failure::Message(label(s)),Failure::Rejected(s)=>Failure::Rejected(label(s)),
        Failure::Denied(s)=>Failure::Denied(label(s)),Failure::Business(s)=>Failure::Business(label(s)),
        Failure::Uncertain(s)=>Failure::Uncertain(label(s)),Failure::Cancelled=>Failure::Cancelled}
}
fn local(_:std::io::Error)->Failure{fail("Không đọc hoặc lưu được dữ liệu tập kết tại máy.")}
fn cancel(c:&AtomicBool)->Result<()>{if c.load(Ordering::Acquire){Err(Failure::Cancelled)}else{Ok(())}}
#[derive(Deserialize)]
pub struct Route{#[serde(alias="Prefix")]prefix:String,#[serde(alias="Slot")]slot:String,#[serde(alias="Root")]root:String,#[serde(alias="Aliases")]aliases:Vec<String>}
#[derive(Deserialize)]
pub struct Profile{#[serde(alias="Auth")]auth:String,#[serde(alias="Routes")]routes:Vec<Route>,#[serde(alias="Paths")]paths:HashMap<String,String>,#[serde(alias="Fields")]fields:HashMap<String,String>,#[serde(alias="Form")]form:HashMap<String,String>,#[serde(alias="JobValue")]#[serde(rename="jobValue")]job_value:String,#[serde(alias="KnownErrors")]#[serde(rename="knownErrors")]known_errors:Vec<String>}
impl Profile{
    pub fn embedded()->Result<Self>{
        let data=include_bytes!(concat!(env!("OUT_DIR"),"/hy1-profile.json"));
        if data.is_empty(){return Err(fail("Bản build kiểm thử chưa tích hợp cấu hình HY1. Sử dụng bản phát hành chính thức."));}
        Self::parse_embedded(data)
    }
    fn parse_embedded(data:&[u8])->Result<Self>{
        if !format!("{:X}",Sha256::digest(data)).eq_ignore_ascii_case(PROFILE_HASH){return Err(fail("Cấu hình HY1 tích hợp không đúng phiên bản."));}
        let p:Self=serde_json::from_slice(data).map_err(|_|fail("Cấu hình HY1 tích hợp không hợp lệ."))?;
        p.validate()?;Ok(p)
    }
    fn validate(&self)->Result<()>{
        for k in ["login","logout","auth","pending","load","scan"]{if !self.paths.contains_key(k){return Err(fail("Cấu hình tập kết không hợp lệ."));}}
        for k in ["data","error","messages","status","site","jobType","pending","match","token","code","order","job","pick","point"]{
            if !self.fields.contains_key(k){return Err(fail("Cấu hình tập kết không hợp lệ."));}
        }
        self.route()?;Ok(())
    }
    fn route(&self)->Result<&Route>{
        if self.routes.len()!=1||self.routes[0].slot!="HY1"{return Err(fail("Cấu hình phải chỉ có duy nhất kho HY1."));}Ok(&self.routes[0])
    }
}
/// Reject duplicate keys before serde_json can collapse them, including case variants.
struct Unique(Value);
impl<'de> Deserialize<'de> for Unique{
    fn deserialize<D:serde::Deserializer<'de>>(d:D)->std::result::Result<Self,D::Error>{
        use serde::de::{Visitor,MapAccess,SeqAccess,Error};
        struct V;
        impl<'de> Visitor<'de> for V{
            type Value=Unique;
            fn expecting(&self,f:&mut fmt::Formatter)->fmt::Result{f.write_str("unique JSON value")}
            fn visit_bool<E:Error>(self,v:bool)->std::result::Result<Unique,E>{Ok(Unique(Value::Bool(v)))}
            fn visit_i64<E:Error>(self,v:i64)->std::result::Result<Unique,E>{Ok(Unique(Value::from(v)))}
            fn visit_u64<E:Error>(self,v:u64)->std::result::Result<Unique,E>{Ok(Unique(Value::from(v)))}
            fn visit_f64<E:Error>(self,v:f64)->std::result::Result<Unique,E>{Ok(Unique(Value::from(v)))}
            fn visit_str<E:Error>(self,v:&str)->std::result::Result<Unique,E>{Ok(Unique(Value::String(v.into())))}
            fn visit_unit<E:Error>(self)->std::result::Result<Unique,E>{Ok(Unique(Value::Null))}
            fn visit_none<E:Error>(self)->std::result::Result<Unique,E>{self.visit_unit()}
            fn visit_seq<A:SeqAccess<'de>>(self,mut a:A)->std::result::Result<Unique,A::Error>{let mut v=vec![];while let Some(Unique(x))=a.next_element::<Unique>()?{v.push(x);}Ok(Unique(Value::Array(v)))}
            fn visit_map<A:MapAccess<'de>>(self,mut a:A)->std::result::Result<Unique,A::Error>{let mut m=Map::new();let mut seen=std::collections::HashSet::new();while let Some((k,Unique(v)))=a.next_entry::<String,Unique>()?{if !seen.insert(k.to_lowercase()){return Err(A::Error::custom("duplicate key"));}m.insert(k,v);}Ok(Unique(Value::Object(m)))}
        }
        d.deserialize_any(V)
    }
}
fn find<'a>(v:&'a Value,k:&str)->Option<&'a Value>{v.as_object()?.iter().find(|(key,_)|key.eq_ignore_ascii_case(k)).map(|(_,v)|v)}
fn parts<'a>(p:&Profile,v:&'a Value)->Result<Vec<&'a Value>>{
    if !v.is_object(){return Err(fail("Phản hồi tập kết không hợp lệ."));}
    let mut a=vec![v];if let Some(n)=find(v,&p.fields["data"]){if n.is_object(){a.push(n);}}Ok(a)
}
fn text(v:&Value)->String{v.as_str().map(str::to_owned).unwrap_or_else(||v.to_string()).trim().to_owned()}
fn field(p:&Profile,v:&Value,k:&str)->Result<Option<String>>{
    let mut r=None;for part in parts(p,v)?{if let Some(x)=find(part,&p.fields[k]){if x.is_null(){continue;}let t=text(x);if r.as_ref().is_some_and(|y|y!=&t){return Err(fail("Phản hồi tập kết mâu thuẫn."));}r=Some(t);}}Ok(r)
}
fn empty(v:&Value)->bool{v.is_null()||v.as_str().is_some_and(|s|s.trim().is_empty())||v.as_array().is_some_and(|a|a.is_empty())||v.as_object().is_some_and(|o|o.is_empty())}
fn known_code(p:&Profile,v:&Value)->Option<String>{
    match v{
        Value::String(s)=>p.known_errors.iter().find(|c|c.eq_ignore_ascii_case(s.trim())).cloned(),
        Value::Array(a)=>a.iter().find_map(|x|known_code(p,x)),
        Value::Object(o)=>o.values().find_map(|x|known_code(p,x)),
        _=>None
    }
}
fn success(p:&Profile,v:&Value,required:bool)->Result<()>{
    let nodes=parts(p,v)?;
    // An explicit error in any envelope takes priority over an unknown status.
    for part in &nodes{
        for k in ["error","messages"]{if find(part,&p.fields[k]).is_some_and(|e|!empty(e)){
            let safe=["error","messages","code"].iter().filter_map(|key|find(part,&p.fields[*key]))
                .find_map(|value|known_code(p,value));
            return Err(Failure::Business(match safe{Some(c)=>format!("WMS từ chối tác vụ tập kết ({c})."),None=>"WMS trả lỗi nghiệp vụ chưa nhận diện được mã.".into()}));
        }}
    }
    let mut ok=false;let mut unknown=false;
    for part in nodes{
        if let Some(s)=find(part,&p.fields["status"]){
            if s.is_null()||s.as_str().is_some_and(|s|s.trim().is_empty()){continue;}
            match text(s).to_ascii_uppercase().as_str(){
                "TRUE"|"SUCCESS"|"SUCCEEDED"|"OK"=>ok=true,
                "FALSE"|"FAIL"|"FAILED"|"ERROR"=>return Err(Failure::Business("WMS xác nhận tác vụ thất bại.".into())),
                _=>unknown=true
            }
        }
    }
    if unknown{return Err(fail("Trạng thái phản hồi WMS chưa nhận diện được."));}
    if required&&!ok{return Err(fail("WMS thiếu xác nhận thành công."));}Ok(())
}
fn site(p:&Profile,r:&Route,v:&Value)->Result<bool>{
    let mut found=false;for part in parts(p,v)?{if let Some(x)=find(part,&p.fields["site"]){
        if x.is_null(){continue;}let s=x.as_str().ok_or_else(||fail("WMS trả thông tin kho không hợp lệ."))?.trim();
        if s.is_empty(){continue;}if !r.aliases.iter().any(|a|a.eq_ignore_ascii_case(s)){return Err(fail("WMS xác nhận tài khoản thuộc kho khác HY1."));}found=true;
    }}Ok(found)
}
fn body(p:&Profile,pairs:&[(&str,Value)])->Value{
    Value::Object(pairs.iter().map(|(k,v)|(p.fields[*k].clone(),v.clone())).collect())
}
enum Body{Blank,Json(Value),Form(HashMap<String,String>)}
struct Response{status:u16,bytes:Vec<u8>}
trait Transport{fn post(&self,url:Url,token:Option<&str>,body:Body)->Result<Response>;}
struct Http(Client);
impl Http{fn new()->Result<Self>{
    static CLIENT:std::sync::OnceLock<std::result::Result<Client,reqwest::Error>>=std::sync::OnceLock::new();
    CLIENT.get_or_init(||Client::builder().redirect(reqwest::redirect::Policy::none()).retry(reqwest::retry::never())
        .timeout(Duration::from_secs(60)).pool_idle_timeout(Duration::from_secs(60)).user_agent(concat!("SupraHangChan/",env!("CARGO_PKG_VERSION"))).build()).as_ref().map(|c|Self(c.clone())).map_err(|_|fail("Không khởi tạo được kết nối tập kết."))
}}
impl Transport for Http{
    fn post(&self,url:Url,token:Option<&str>,body:Body)->Result<Response>{
        let mut req=self.0.post(url).header("Accept","application/json, text/plain, */*");if let Some(t)=token{req=req.bearer_auth(t);}
        req=match body{Body::Blank=>req.header("Content-Type","application/json; charset=utf-8").body(""),Body::Json(v)=>req.header("Content-Type","application/json; charset=utf-8").json(&v),Body::Form(mut f)=>{
            let r=req.form(&f);use zeroize::Zeroize;for value in f.values_mut(){value.zeroize();}r
        }};
        let res=req.send().map_err(|e|fail(if e.is_timeout(){"Hết thời gian chờ WMS."}else{"Không kết nối được WMS."}))?;
        let status=res.status().as_u16();
        let mut bytes=vec![];res.take(1_048_577).read_to_end(&mut bytes).map_err(|_|fail("Không đọc được phản hồi WMS."))?;
        if bytes.len()>1_048_576{return Err(fail("Phản hồi WMS quá lớn."));}Ok(Response{status,bytes})
    }
}
fn url(root:&str,path:&str)->Result<Url>{
    let root=Url::parse(root).map_err(|_|fail("Địa chỉ kết nối không hợp lệ."))?;
    let uri=root.join(path).map_err(|_|fail("Địa chỉ kết nối không hợp lệ."))?;
    if root.scheme()!="https"||uri.scheme()!="https"||root.host_str()!=uri.host_str()||root.port_or_known_default()!=uri.port_or_known_default()||!uri.username().is_empty()||uri.password().is_some(){return Err(fail("Địa chỉ kết nối không hợp lệ."));}Ok(uri)
}
fn send<T:Transport>(http:&T,p:&Profile,root:&str,action:&str,token:Option<&str>,payload:Body,c:&AtomicBool)->Result<Option<Value>>{
    cancel(c)?;let resp=http.post(url(root,&p.paths[action])?,token,payload)?;
    if action=="logout"&&resp.status==401{return Ok(None);}
    if token.is_some()&&resp.status==401{return Err(Failure::Rejected("Phiên tập kết đã hết hiệu lực hoặc bị thu hồi. Đăng nhập lại chủ động tại tab Tài khoản tập kết.".into()));}
    if resp.status==403{return Err(Failure::Denied("WMS từ chối quyền truy cập (HTTP 403). Không tự đăng nhập lại.".into()));}
    if !(200..300).contains(&resp.status){
        let message=format!("WMS trả HTTP {}.",resp.status);
        if (400..500).contains(&resp.status)&&resp.status!=408{return Err(Failure::Denied(message));}
        return Err(fail(message));
    }
    if action=="logout"&&resp.bytes.is_empty(){return Ok(None);}
    let data=Zeroizing::new(resp.bytes);let Unique(v)=serde_json::from_slice::<Unique>(&data).map_err(|_|fail("Phản hồi WMS không đúng định dạng hoặc trùng trường."))?;
    Ok(Some(v))
}
fn request<T:Transport>(http:&T,p:&Profile,root:&str,action:&str,token:Option<&str>,payload:Body,c:&AtomicBool)->Result<Value>{send(http,p,root,action,token,payload,c)?.ok_or_else(||fail("Phản hồi tập kết không hợp lệ."))}
fn read_pending<T:Transport>(http:&T,p:&Profile,r:&Route,token:&str,c:&AtomicBool)->Result<bool>{
    let reply=request(http,p,&r.root,"pending",Some(token),Body::Json(body(p,&[("jobType",Value::String(p.job_value.clone()))])),c).map_err(|e|stage(e,"Kiểm tra Job"))?;
    success(p,&reply,false).map_err(|e|stage(e,"Kiểm tra Job"))?;site(p,r,&reply)?;
    let pending=field(p,&reply,"pending")?.and_then(|v|v.to_ascii_lowercase().parse::<bool>().ok()).ok_or_else(||fail("WMS chưa xác nhận được Job tại HY1."))?;
    if pending&&!field(p,&reply,"match")?.is_some_and(|v|v.eq_ignore_ascii_case("true")){return Err(fail("Tài khoản đang thực hiện Job khác."));}Ok(pending)
}
pub struct Gather{sessions:Sessions,http:Http}
impl Gather{
    pub fn new(root:std::path::PathBuf)->Result<Self>{Ok(Self{sessions:Sessions::new(root),http:Http::new()?})}
    pub fn sessions(&self)->&Sessions{&self.sessions}
    pub fn startup(&self,c:&AtomicBool)->Result<bool>{
        if !self.sessions.activated()||self.sessions.account(Slot::Hy1).map_err(local)?.is_none()||self.sessions.account(Slot::Client).map_err(local)?.is_none()||self.sessions.load().map_err(local)?.paused{return Ok(false);}
        self.with_session(false,true,c,|_,_,_,_|Ok(()))?;Ok(true)
    }
    pub fn login(&self,c:&AtomicBool)->Result<()>{self.with_session(true,true,c,|_,_,_,_|Ok(()))}
    pub fn logout(&self,c:&AtomicBool)->Result<()>{
        let _lock=self.sessions.lock().map_err(local)?;let state=self.sessions.load().map_err(local)?;
        if let Some(token)=state.token.as_deref(){let p=Profile::embedded()?;
            if let Some(reply)=send(&self.http,&p,&p.auth,"logout",Some(token),Body::Blank,c)?{success(&p,&reply,false)?;}
        }
        self.sessions.save(&Session::empty(true)).map_err(local)
    }
    fn with_session<F>(&self,explicit:bool,verify:bool,c:&AtomicBool,action:F)->Result<()>
    where F:FnOnce(&Profile,&Route,&str,Option<bool>)->Result<()>{
        let _lock=self.sessions.lock().map_err(local)?;
        if !self.sessions.activated(){return Err(fail("Chưa kích hoạt chức năng tập kết tại tab Tài khoản tập kết."));}
        let p=Profile::embedded()?;let r=p.route()?;
        let account=self.sessions.account(Slot::Hy1).map_err(local)?.ok_or_else(||fail("Chưa lưu tài khoản tập kết HY1."))?;
        let config=self.sessions.account(Slot::Client).map_err(local)?.ok_or_else(||fail("Chưa có cấu hình xác thực WMS được cấp phép."))?;
        let mut state=self.sessions.load().map_err(local)?;
        if state.paused&&!explicit{return Err(fail("Phiên tập kết đã dừng. Bấm Đăng nhập tại tab Tài khoản tập kết."));}
        self.sessions.verify_binding(&state).map_err(|_|fail("Cấu hình khác với phiên đã lưu. Hãy đăng xuất chủ động trước khi đăng nhập."))?;
        let binding=self.sessions.binding().map_err(local)?;
        let mut login_reply=None;let mut preflight=None;
        let result=(||{
            if state.token.is_none(){
                // Pause before network login; a crash must not cause a silent repeated login.
                self.sessions.save(&Session::empty(true)).map_err(local)?;
                let form=p.form.iter().map(|(k,v)|(k.clone(),match v.as_str(){"{user}"=>account.username.clone(),"{password}"=>account.password.clone(),"{device}"=>config.username.clone(),"{secret}"=>config.password.clone(),_=>v.clone()})).collect();
                let reply=request(&self.http,&p,&p.auth,"login",None,Body::Form(form),c)?;
                success(&p,&reply,false).map_err(|e|stage(e,"Đăng nhập"))?;
                let token=field(&p,&reply,"token")?.filter(|t|!t.trim().is_empty()).ok_or_else(||fail("Không thể đăng nhập tài khoản tập kết HY1."))?;
                state=Session{token:Some(token),binding:Some(binding),paused:true};
                self.sessions.save(&state).map_err(local)?;
                login_reply=Some(reply);
            }
            let token=state.token.as_deref().ok_or_else(||fail("Chưa có phiên tập kết HY1."))?;
            if verify||login_reply.is_some(){
                state.paused=true;self.sessions.save(&state).map_err(local)?;
                let authenticated=request(&self.http,&p,&p.auth,"auth",Some(token),Body::Blank,c)?;
                success(&p,&authenticated,false).map_err(|e|stage(e,"Xác thực phiên"))?;
                let mut known=site(&p,r,&authenticated)?;
                if let Some(reply)=login_reply.as_ref(){known=site(&p,r,reply)?||known;}
                if !known{preflight=Some(read_pending(&self.http,&p,r,token,c)?);}
                state.paused=false;self.sessions.save(&state).map_err(local)?;
            }
            cancel(c)?;action(&p,r,token,preflight)
        })();
        if matches!(&result,Err(Failure::Rejected(_))){self.sessions.save(&Session::empty(true)).map_err(local)?;}
        result
    }
    pub fn run(&self,so:&str,c:&AtomicBool)->Result<()>{
        if self.sessions.pending(so).map_err(local)?{return Err(fail("SO có kết quả tập kết chưa xác minh. Kiểm tra WMS trước khi xử lý lại."));}
        let profile=Profile::embedded()?;let route=profile.route()?;
        if !so.starts_with(&route.prefix)||so.len()<=route.prefix.len(){return Err(fail("SO không thuộc phạm vi tập kết HY1."));}
        self.with_session(false,false,c,|p,r,token,preflight|run_job(&self.http,&self.sessions,p,r,token,so,preflight,c))
    }
}
fn run_job<T:Transport>(http:&T,sessions:&Sessions,p:&Profile,r:&Route,token:&str,so:&str,preflight:Option<bool>,c:&AtomicBool)->Result<()>{
    if sessions.pending(so).map_err(local)?{return Err(fail("SO đang chờ xác minh kết quả tập kết."));}
    let has=match preflight{Some(v)=>v,None=>read_pending(http,p,r,token,c)?};
    if !has{
        let outcome=request(http,p,&r.root,"load",Some(token),Body::Json(body(p,&[("jobType",Value::String(p.job_value.clone()))])),c)
            .and_then(|reply|success(p,&reply,true));
        match outcome{
            Ok(())=>{},
            Err(Failure::Message(reason))=>{
                // A read-only check may establish the job; never resend an uncertain load.
                if !read_pending(http,p,r,token,c).map_err(|e|stage(e,"Đối chiếu Job"))?{
                    return Err(fail(format!("Khởi tạo Job chưa xác minh: {reason}")));
                }
            },
            Err(e)=>return Err(stage(e,"Khởi tạo Job"))
        }
    }
    let scan=|code:&str,order:Value,job:Value,pick:Value|Body::Json(body(p,&[("code",Value::String(code.into())),("order",order),("job",job),("pick",pick)]));
    let reply=request(http,p,&r.root,"scan",Some(token),scan(so,Value::Null,Value::Null,Value::Null),c).map_err(|e|stage(e,"Quét SO"))?;
    success(p,&reply,false).map_err(|e|stage(e,"Quét SO"))?;
    let order=field(p,&reply,"order")?;let point=field(p,&reply,"point")?;let job=field(p,&reply,"job")?;let pick=field(p,&reply,"pick")?;
    if !order.as_ref().is_some_and(|v|v.eq_ignore_ascii_case(so))||[&point,&job,&pick].iter().any(|x|x.as_ref().map_or(true,|s|s.trim().is_empty())){
        return Err(fail("Thông tin SO, Job hoặc điểm tập kết không hợp lệ."));
    }
    cancel(c)?;
    sessions.mark_pending(so).map_err(local)?;
    let result=request(http,p,&r.root,"scan",Some(token),scan(&point.unwrap().to_uppercase(),Value::String(so.into()),Value::String(job.unwrap()),Value::String(pick.unwrap())),c).and_then(|v|success(p,&v,true));
    match result{
        Ok(())=>Ok(()),
        Err(Failure::Message(s))=>Err(Failure::Uncertain(format!("Xác nhận tập kết: {s}"))),
        Err(e)=>Err(stage(e,"Xác nhận tập kết; kiểm tra WMS, không tự gửi lại"))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::cell::RefCell;
    #[test]fn embedded_integrity(){
        assert!(Profile::parse_embedded(b"{}").is_err());
        let data=include_bytes!(concat!(env!("OUT_DIR"),"/hy1-profile.json"));
        if !data.is_empty(){let p=Profile::embedded().unwrap();assert_eq!(p.routes.len(),1);assert_eq!(p.route().unwrap().slot,"HY1");}
        else{assert!(Profile::embedded().is_err());}
    }
    fn profile()->Profile{
        let keys=["data","error","messages","status","site","jobType","pending","match","token","code","order","job","pick","point"];
        Profile{auth:"https://example.invalid/".into(),routes:vec![Route{prefix:"SO".into(),slot:"HY1".into(),root:"https://example.invalid/".into(),aliases:vec!["HY1".into()]}],paths:["login","auth","logout","pending","load","scan"].iter().map(|s|(s.to_string(),s.to_string())).collect(),fields:keys.iter().map(|s|(s.to_string(),s.to_string())).collect(),form:HashMap::new(),job_value:"synthetic".into(),known_errors:vec![]}
    }
    struct Mock{responses:RefCell<std::collections::VecDeque<Response>>,calls:RefCell<Vec<String>>}
    impl Transport for Mock{fn post(&self,url:Url,_:Option<&str>,_:Body)->Result<Response>{self.calls.borrow_mut().push(url.path().into());self.responses.borrow_mut().pop_front().ok_or_else(||fail("unexpected request"))}}
    fn mock(v:&[&str])->Mock{Mock{responses:RefCell::new(v.iter().map(|s|Response{status:200,bytes:s.as_bytes().to_vec()}).collect()),calls:RefCell::new(vec![])}}
    #[test]fn strict_response(){
        let p=profile();
        assert!(serde_json::from_str::<Unique>(r#"{"status":true,"STATUS":false}"#).is_err());
        assert!(success(&p,&serde_json::json!({"status":true,"data":{"status":false}}),true).is_err());
        assert!(success(&p,&serde_json::json!({}),true).is_err());
        assert!(success(&p,&serde_json::json!({"status":true,"messages":{},"error":null}),true).is_ok());
        assert!(matches!(success(&p,&serde_json::json!({"status":true,"messages":{"message":"failure"}}),true),Err(Failure::Business(_))));
        assert!(matches!(success(&p,&serde_json::json!({"status":false}),false),Err(Failure::Business(_))));
        assert!(matches!(success(&p,&serde_json::json!({"status":"unknown"}),true),Err(Failure::Message(_))));
        assert!(matches!(success(&p,&serde_json::json!({"status":"unknown","data":{"status":false}}),true),Err(Failure::Business(_))));
        assert!(site(&p,p.route().unwrap(),&serde_json::json!({"site":"HY2"})).is_err());
        assert!(url("https://example.invalid/","https://other.invalid/").is_err());
    }
    #[test]fn uncertain_gather_never_replays(){
        let dir=tempfile::tempdir().unwrap();let sessions=Sessions::new(dir.path().into());let p=profile();let r=p.route().unwrap();let c=AtomicBool::new(false);
        let h=mock(&[r#"{"pending":true,"match":true}"#,r#"{"order":"SO123","point":"P1","job":"J1","pick":"X1"}"#,r#"{}"#]);
        assert!(matches!(run_job(&h,&sessions,&p,r,"mock","SO123",None,&c),Err(Failure::Uncertain(_))));assert!(sessions.pending("SO123").unwrap());
        assert!(run_job(&h,&sessions,&p,r,"mock","SO123",None,&c).is_err());assert_eq!(h.calls.borrow().len(),3);
    }
    #[test]fn job_load_uncertain_readback_no_replay(){
        let dir=tempfile::tempdir().unwrap();let sessions=Sessions::new(dir.path().into());let p=profile();let r=p.route().unwrap();let c=AtomicBool::new(false);
        let h=mock(&[r#"{"pending":false}"#,r#"{}"#,r#"{"pending":true,"match":true}"#,r#"{"order":"SO123","point":"P1","job":"J1","pick":"X1"}"#,r#"{"status":true}"#]);
        run_job(&h,&sessions,&p,r,"mock","SO123",None,&c).unwrap();
        assert_eq!(&*h.calls.borrow(),&["/pending","/load","/pending","/scan","/scan"]);
    }
    #[test]fn explicit_business_failure_never_auto_reconciles(){
        let dir=tempfile::tempdir().unwrap();let sessions=Sessions::new(dir.path().into());let p=profile();let r=p.route().unwrap();let c=AtomicBool::new(false);
        let h=mock(&[r#"{"pending":true,"match":true}"#,r#"{"order":"SO123","point":"P1","job":"J1","pick":"X1"}"#,r#"{"status":false}"#]);
        assert!(matches!(run_job(&h,&sessions,&p,r,"mock","SO123",None,&c),Err(Failure::Business(_))));
        assert!(sessions.pending("SO123").unwrap());assert_eq!(h.calls.borrow().len(),3);
    }
    #[test]fn successful_gather_still_needs_independent_readback(){
        let dir=tempfile::tempdir().unwrap();let sessions=Sessions::new(dir.path().into());let p=profile();let r=p.route().unwrap();let c=AtomicBool::new(false);
        let h=mock(&[r#"{"pending":false}"#,r#"{"status":"OK"}"#,r#"{"order":"SO123","point":"P1","job":"J1","pick":"X1"}"#,r#"{"status":true}"#]);
        run_job(&h,&sessions,&p,r,"mock","SO123",None,&c).unwrap();assert!(sessions.pending("SO123").unwrap());
        sessions.confirm_pending("SO123").unwrap();assert!(!sessions.pending("SO123").unwrap());
    }
}
