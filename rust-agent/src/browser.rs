//! Three lazily-created native WebView2 controllers, one shared profile/environment.
//! UI-thread only. Callbacks only set transient signals, no recorder or log.
//! The host must queue UI commands instead of reentering an active COM call.
use std::{cell::Cell,rc::Rc,path::Path,os::windows::ffi::OsStrExt,sync::mpsc,time::{Duration,Instant},thread};
use windows::{core::{Interface,PCWSTR,PWSTR},Win32::{Foundation::{HWND,RECT},UI::WindowsAndMessaging::*}};
use webview2_com::{*,Microsoft::Web::WebView2::Win32::*};
use reqwest::Url;
use serde_json::Value;
type Result<T>=std::result::Result<T,String>;
fn err(_:impl std::fmt::Display)->String{"Không hoàn tất thao tác WebView2. Kiểm tra WMS và WebView2 Runtime.".into()}
pub const LOGIN:&str="https://auth-supra.winmart.vn/login";
pub const LIST:&str="https://wms-supra.winmart.vn/sft3/app/saleorder/list";
pub const CORRECTION:&str="https://wms-supra.winmart.vn/sft3/app/manager/sohandover";
pub fn detail(so:&str)->Result<String>{if !crate::workflow::valid_so(so){return Err("Mã SO không hợp lệ.".into());}Ok(format!("https://wms-supra.winmart.vn/sft3/app/saleorder/details/{so}?PickType=PickOrder"))}
pub fn allowed(value:&str)->bool{
    Url::parse(value).ok().is_some_and(|u|u.scheme()=="https"&&u.port_or_known_default()==Some(443)&&u.username().is_empty()&&u.password().is_none()&&matches!(u.host_str(),Some("wms-supra.winmart.vn"|"auth-supra.winmart.vn")))
}
fn login_url(value:&str)->bool{Url::parse(value).ok().is_some_and(|u|u.host_str()==Some("auth-supra.winmart.vn")||u.path().to_ascii_lowercase().contains("/login"))}
fn app_url(value:&str)->bool{Url::parse(value).ok().is_some_and(|u|allowed(value)&&u.host_str()==Some("wms-supra.winmart.vn")&&u.path().starts_with("/sft3/app/")&&!login_url(value))}
pub fn pump()->Result<()>{
    let mut msg=MSG::default();
    unsafe{while PeekMessageW(&mut msg,None,0,0,PM_REMOVE).as_bool(){
        if msg.message==WM_QUIT{PostQuitMessage(msg.wParam.0 as i32);return Err("Ứng dụng đang đóng.".into());}
        let _=TranslateMessage(&msg);DispatchMessageW(&msg);
    }}Ok(())
}
fn wait<T>(rx:mpsc::Receiver<T>,timeout:Duration)->Result<T>{
    let until=Instant::now()+timeout;
    loop{match rx.try_recv(){Ok(x)=>return Ok(x),Err(mpsc::TryRecvError::Disconnected)=>return Err("WebView2 không phản hồi.".into()),Err(mpsc::TryRecvError::Empty)=>{}}
        if Instant::now()>=until{return Err("Hết thời gian chờ WebView2.".into());}
        pump()?;thread::sleep(Duration::from_millis(8));
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Page{Print=0,Correction=1,Sku=2}
#[derive(Default)]
pub struct Signals{generation:Cell<u64>,failed:Cell<bool>}
impl Signals{pub fn generation(&self)->u64{self.generation.get()}pub fn failed(&self)->bool{self.failed.get()}fn invalidate(&self){self.generation.set(self.generation.get().wrapping_add(1));}}
pub struct Environment{inner:ICoreWebView2Environment,signals:Rc<Signals>}
impl Environment{
    /// Caller initializes STA COM and keeps parent HWNDs alive.
    pub fn create(profile:&Path)->Result<Self>{
        let wide:Vec<u16>=profile.as_os_str().encode_wide().chain(Some(0)).collect();
        let (tx,rx)=mpsc::channel();
        let handler=CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move|hr,env|{let _=tx.send(hr.map_err(err).and_then(|_|env.ok_or_else(||"Không tạo được môi trường WebView2.".into())));Ok(())}));
        unsafe{CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(),PCWSTR(wide.as_ptr()),None::<&ICoreWebView2EnvironmentOptions>,&handler).map_err(err)?;}
        let inner=wait(rx,Duration::from_secs(40))??;
        Ok(Self{inner,signals:Rc::new(Signals::default())})
    }
    pub fn signals(&self)->Rc<Signals>{self.signals.clone()}
    pub fn open(&self,parent:HWND,page:Page)->Result<View>{
        let(tx,rx)=mpsc::channel();
        let handler=CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move|hr,v|{let _=tx.send(hr.map_err(err).and_then(|_|v.ok_or_else(||"Không tạo được cửa sổ WMS.".into())));Ok(())}));
        unsafe{self.inner.CreateCoreWebView2Controller(parent,&handler).map_err(err)?;}
        let controller=wait(rx,Duration::from_secs(40))??;
        let core=unsafe{controller.CoreWebView2().map_err(err)?};
        let result=View{controller,core,signals:self.signals.clone(),wake:Rc::new(Cell::new(0)),visible:Cell::new(false),active:Cell::new(false),page};
        result.configure()?;
        Ok(result)
    }
}
pub struct View{
    controller:ICoreWebView2Controller,core:ICoreWebView2,
    signals:Rc<Signals>,wake:Rc<Cell<u64>>,visible:Cell<bool>,active:Cell<bool>,page:Page
}
impl Drop for View{fn drop(&mut self){unsafe{let _=self.controller.Close();}}}
fn bump(cell:&Cell<u64>){cell.set(cell.get().wrapping_add(1));}
impl View{
    pub fn browser_process_id(&self)->Result<u32>{let mut id=0;unsafe{self.core.BrowserProcessId(&mut id).map_err(err)?;}if id==0{return Err("Không xác định được tiến trình WebView2.".into());}Ok(id)}
    fn configure(&self)->Result<()>{
        unsafe{
            let s=self.core.Settings().map_err(err)?;
            s.SetAreDevToolsEnabled(false).map_err(err)?;
            s.SetAreDefaultContextMenusEnabled(false).map_err(err)?;
            s.SetAreHostObjectsAllowed(false).map_err(err)?;
            s.SetIsWebMessageEnabled(true).map_err(err)?;
            let settings=s.cast::<ICoreWebView2Settings4>().map_err(err)?;
            settings.SetIsPasswordAutosaveEnabled(true).map_err(err)?;
            settings.SetIsGeneralAutofillEnabled(false).map_err(err)?;
            self.controller.SetIsVisible(false).map_err(err)?;
            let mut token=0;let signals=self.signals.clone();let wake=self.wake.clone();
            self.core.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move|_,args|{
                if let Some(a)=args{let mut p=PWSTR::null();a.Uri(&mut p)?;let uri=CoTaskMemPWSTR::from(p).to_string();
                    if !allowed(&uri){a.SetCancel(true)?;return Ok(());}
                    if login_url(&uri){signals.invalidate();}bump(&wake);
                }Ok(())
            })),&mut token).map_err(err)?;
            let wake=self.wake.clone();
            self.core.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move|_,_|{bump(&wake);Ok(())})),&mut token).map_err(err)?;
            let signals=self.signals.clone();let wake=self.wake.clone();
            self.core.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move|_,_|{signals.failed.set(true);signals.invalidate();bump(&wake);Ok(())})),&mut token).map_err(err)?;
            self.core.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_,args|{if let Some(a)=args{a.SetHandled(true)?;}Ok(())})),&mut token).map_err(err)?;
            let wake=self.wake.clone();
            self.core.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move|_,args|{
                if let Some(a)=args{
                    let mut p=PWSTR::null();a.Source(&mut p)?;let source=CoTaskMemPWSTR::from(p).to_string();
                    if !app_url(&source){return Ok(());}
                    let mut p=PWSTR::null();if a.TryGetWebMessageAsString(&mut p).is_ok(){
                        // Fixed, non-data wake signal only. No content, event metadata or history retained.
                        if CoTaskMemPWSTR::from(p).to_string()=="supra_dom_ready_v2"{bump(&wake);}
                    }
                }Ok(())
            })),&mut token).map_err(err)?;
        }
        let scripts=match self.page{Page::Print=>vec![crate::WMS_PRINT_JS,crate::WMS_PRINTER_JS],Page::Correction=>vec![crate::WMS_CORRECTION_JS],Page::Sku=>vec![crate::WMS_SKU_JS]};
        for script in scripts{self.init_script(script)?;}
        Ok(())
    }
    fn init_script(&self,script:&str)->Result<()>{
        let (tx,rx)=mpsc::channel();let handler=AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move|hr,_|{let _=tx.send(hr.map_err(err));Ok(())}));
        let s=CoTaskMemPWSTR::from(script);unsafe{self.core.AddScriptToExecuteOnDocumentCreated(*s.as_ref().as_pcwstr(),&handler).map_err(err)?;}
        wait(rx,Duration::from_secs(15))?
    }
    pub fn source(&self)->Result<String>{unsafe{let mut p=PWSTR::null();self.core.Source(&mut p).map_err(err)?;Ok(CoTaskMemPWSTR::from(p).to_string())}}
    pub fn bounds(&self,width:i32,height:i32)->Result<()>{unsafe{self.controller.SetBounds(RECT{left:0,top:0,right:width.max(1),bottom:height.max(1)}).map_err(err)}}
    pub fn visible(&self,show:bool)->Result<()>{
        if self.visible.get()==show{return Ok(());}
        if show{self.resume()?;}
        unsafe{self.controller.SetIsVisible(show).map_err(err)?;}
        self.visible.set(show);Ok(())
    }
    pub fn resume(&self)->Result<()>{
        unsafe{
            if let Ok(v)=self.core.cast::<ICoreWebView2_3>(){v.Resume().map_err(err)?;}
            if let Ok(v)=self.core.cast::<ICoreWebView2_19>(){let _=v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);}
        }Ok(())
    }
    pub fn navigate(&self,url:&str)->Result<()>{
        if !allowed(url){return Err("Địa chỉ WMS không hợp lệ.".into());}
        self.resume()?;let s=CoTaskMemPWSTR::from(url);
        unsafe{self.core.Navigate(*s.as_ref().as_pcwstr()).map_err(err)}
    }
    pub fn clear_profile(&self,all:bool)->Result<()>{
        if self.active.get(){return Err("Không xóa dữ liệu khi đang thực hiện nghiệp vụ.".into());}
        self.signals.invalidate();let p=unsafe{self.core.cast::<ICoreWebView2_13>().map_err(err)?.Profile().map_err(err)?.cast::<ICoreWebView2Profile2>().map_err(err)?};
        let(tx,rx)=mpsc::channel();let handler=ClearBrowsingDataCompletedHandler::create(Box::new(move|hr|{let _=tx.send(hr.map_err(err));Ok(())}));
        unsafe{if all{p.ClearBrowsingDataAll(&handler)}else{p.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE,&handler)}.map_err(err)?;}
        wait(rx,Duration::from_secs(40))?
    }
    pub fn eval(&self,script:&str)->Result<Value>{
        if self.signals.failed(){return Err("WebView2 bị lỗi. Kiểm tra WMS trước khi tiếp tục.".into());}
        if !app_url(&self.source()?){return Err("Chưa đăng nhập WMS hoặc sai trang nghiệp vụ.".into());}
        self.eval_inner(script)
    }
    /// Fixed synthetic smoke only: no user code, no business URL, no network.
    pub(crate) fn smoke_eval(&self)->Result<()>{
        if !std::env::args().any(|a|a=="--webview-smoke"){return Err("SMOKE_ONLY".into());}
        self.active.set(true);
        let result=self.eval_inner("({value: 2+3, observer: typeof window.__supraWakeV2 === 'function'})");
        self.active.set(false);
        let _=self.eval_inner("window.__supraWakeV2?.(); true");
        if result?!=serde_json::json!({"value":5,"observer":true}){return Err("WEBVIEW_SCRIPT_EXECUTION_FAILED".into());}Ok(())
    }
    fn eval_inner(&self,script:&str)->Result<Value>{
        let(tx,rx)=mpsc::channel();let handler=ExecuteScriptCompletedHandler::create(Box::new(move|hr,s|{let _=tx.send(hr.map_err(err).map(|_|s));Ok(())}));
        let wrapped;
        let script=if self.active.get(){
            // Reinstall on the first evaluation of each newly navigated document.
            wrapped=format!(r#"(function(){{if(!window.__supraWakeV2){{let timer=0;let o=new MutationObserver(()=>{{if(timer)return;timer=setTimeout(()=>{{timer=0;chrome.webview.postMessage('supra_dom_ready_v2')}},90)}});o.observe(document.documentElement||document,{{subtree:true,childList:true,characterData:true,attributes:true}});window.__supraWakeV2=()=>{{o.disconnect();clearTimeout(timer);delete window.__supraWakeV2}};}}}})();
{script}"#);
            wrapped.as_str()
        }else{script};
        let s=CoTaskMemPWSTR::from(script);unsafe{self.core.ExecuteScript(*s.as_ref().as_pcwstr(),&handler).map_err(err)?;}
        let raw=wait(rx,Duration::from_secs(10))??;
        serde_json::from_str(&raw).map_err(|_|"Không đọc được kết quả WMS.".into())
    }
    /// Only used by the printer autocomplete: the pointer is derived from a fresh
    /// DOM hit test, not persisted or used to locate any business data.
    pub(crate) fn printer_pointer(&self,x:f64,y:f64)->Result<()>{
        if !x.is_finite()||!y.is_finite()||x<0.||y<0.||x>20000.||y>20000.||!app_url(&self.source()?){return Err("Điểm chọn máy in không hợp lệ.".into());}
        for value in [
            serde_json::json!({"type":"mouseMoved","x":x,"y":y,"button":"none"}),
            serde_json::json!({"type":"mousePressed","x":x,"y":y,"button":"left","clickCount":1}),
            serde_json::json!({"type":"mouseReleased","x":x,"y":y,"button":"left","clickCount":1})
        ]{
            let (tx,rx)=mpsc::channel();
            let h=CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|hr,_|{let _=tx.send(hr.map_err(err));Ok(())}));
            let method=CoTaskMemPWSTR::from("Input.dispatchMouseEvent");let args=CoTaskMemPWSTR::from(value.to_string().as_str());
            unsafe{self.core.CallDevToolsProtocolMethod(*method.as_ref().as_pcwstr(),*args.as_ref().as_pcwstr(),&h).map_err(err)?;}
            wait(rx,Duration::from_secs(5))??;
        }Ok(())
    }
    pub fn active(&self,on:bool)->Result<()>{
        self.active.set(on);
        if on{self.resume()?;}
        // No observer is installed on authentication pages. The observer never reads DOM values.
        if app_url(&self.source()?){
            let js=if on{r#"(()=>{if(window.__supraWakeV2)return true;let timer=0;let observer=new MutationObserver(()=>{if(timer)return;timer=setTimeout(()=>{timer=0;chrome.webview.postMessage('supra_dom_ready_v2')},90)});observer.observe(document.documentElement,{subtree:true,childList:true,characterData:true,attributes:true});window.__supraWakeV2=()=>{observer.disconnect();clearTimeout(timer);delete window.__supraWakeV2};return true})()"#}else{r#"(()=>{window.__supraWakeV2?.();return true})()"#};
            let _=self.eval(js);
        }Ok(())
    }
    pub fn sequence(&self)->u64{self.wake.get()}
    /// Active workflow only; fixed fallback if a page mutates without a signal.
    pub fn wait_change(&self,old:u64,max:Duration)->Result<()>{
        let until=Instant::now()+max;
        while self.wake.get()==old&&Instant::now()<until{pump()?;thread::sleep(Duration::from_millis(8));}Ok(())
    }
    pub fn suspend_idle(&self)->Result<bool>{
        if self.active.get()||self.visible.get(){return Ok(false);}
        unsafe{
            if let Ok(v)=self.core.cast::<ICoreWebView2_19>(){let _=v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);}
            let v=match self.core.cast::<ICoreWebView2_3>(){Ok(v)=>v,Err(_)=>return Ok(false)};
            let(tx,rx)=mpsc::channel();let h=TrySuspendCompletedHandler::create(Box::new(move|hr,ok|{let _=tx.send(hr.map_err(err).map(|_|ok));Ok(())}));
            v.TrySuspend(&h).map_err(err)?;
            wait(rx,Duration::from_secs(5))?
        }
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn navigation_scope(){
    assert!(allowed(LIST));assert!(allowed("https://auth-supra.winmart.vn/login"));
    assert!(!allowed("https://wms-supra.winmart.vn.evil.invalid/"));assert!(!allowed("https://wms-supra.winmart.vn:444/"));assert!(!allowed("http://wms-supra.winmart.vn/"));
    assert!(detail("SO123").is_ok());assert!(detail("SO/123").is_err());assert!(!app_url("https://auth-supra.winmart.vn/login"));
}}
