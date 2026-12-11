//! Even-only operation coordinator. WMS calls stay on STA; blocking HY1 calls use a worker.
//! No technical trace or recording. Persistent marker exists only to prevent duplicate writes.
use crate::{browser::{self,Environment,View,Page},store::{self,BusinessStore,PrintEntry,PrintBatch,PrintProgress,Correction},session::Sessions,gather::{Gather,Failure},workflow::{self,Cartons,SkuAudit}};
use serde::{Deserialize,de::DeserializeOwned};
use serde_json::{Value,json};
use chrono::{Local,SecondsFormat};
use std::{cell::{Cell,RefCell},rc::{Rc,Weak},path::{Path,PathBuf},fs,io::Write,sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},time::{Duration,Instant},thread};
use windows::Win32::Foundation::HWND;
pub type Result<T>=std::result::Result<T,String>;
fn msg(e:impl std::fmt::Display)->String{e.to_string()}
fn storage(_:impl std::fmt::Display)->String{"Không đọc hoặc ghi được dữ liệu nghiệp vụ tại máy.".into()}
fn now()->String{Local::now().to_rfc3339_opts(SecondsFormat::Millis,false)}
fn cancel(c:&AtomicBool)->Result<()>{if c.load(Ordering::Acquire){Err("Đã dừng thao tác.".into())}else{Ok(())}}
fn decode<T:DeserializeOwned>(v:Value)->Result<T>{serde_json::from_value(v).map_err(|_|"Phản hồi WMS không hợp lệ.".into())}
fn safe_reason(s:&str)->&str{if s.len()<=80&&!s.is_empty()&&s.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'_'){s}else{"WMS_NOT_READY"}}
#[derive(Default,Deserialize,Clone,Debug)]
#[serde(default,rename_all="camelCase")]
struct PrintPeek{
    ok:bool,reason:String,order_type_known:bool,order_type_even:bool,status_known:bool,status_valid:bool,gather_eligible:bool,
    tab_ready:bool,tab_selected:bool,print_count:u32,dialog_open:bool,range_valid:bool,full_range:bool,
    sku_known:bool,sku_count:u32,total:u32,begin:u32,finish:u32,finish_raw:String,blocking_dialog:bool,print_failure:bool
}
impl PrintPeek{fn cartons(&self)->Cartons{Cartons{sku_count:self.sku_count,total:self.total,begin:self.begin,finish:self.finish}}fn printable(&self)->bool{self.range_valid&&self.sku_count>0&&self.total>0&&self.begin==1&&((self.full_range&&self.finish==self.total)||self.finish==self.total.min(workflow::MAX_PRINT_BATCH))}}
#[derive(Default,Deserialize)]
#[serde(default,rename_all="camelCase")]
struct Handover{
    ok:bool,search_input_count:u32,search_button_count:u32,search_value_matches:bool,row_count:u32,row_action_count:u32,
    update_dialog_count:u32,quantity_input_count:u32,quantity_matches:bool,update_button_count:u32,confirm_dialog_count:u32,confirm_yes_count:u32
}
#[derive(Default,Deserialize,Clone,Debug)]
#[serde(default,rename_all="camelCase")]
pub struct Match{pub sku:String,pub product_name:String,pub pcb:String,pub ordered_quantity:String,pub base_unit:String}
#[derive(Default,Deserialize)]
#[serde(default,rename_all="camelCase")]
struct SkuPage{ok:bool,reason:String,rows:u32,start:u32,end:u32,total:u32,page_size:u32,last:bool,matches:Vec<Match>,all_skus:Vec<Match>}
#[derive(Default,Deserialize)]
#[serde(default)]
struct Action{ok:bool,reason:String}
fn perform(view:&View,ns:&str,action:&str,so:&str,quantity:Option<u32>)->Result<()>{
    let args=if let Some(q)=quantity{format!("{},{},{q}",json!(action),json!(so))}else{format!("{},{}",json!(action),json!(so))};
    let v:Action=decode(view.eval(&format!("window.{ns}?.perform({args}) || {{ok:false,reason:'SCRIPT_MISSING'}}"))?)?;
    if !v.ok{return Err(format!("Không xác nhận được thao tác {action} ({}). Không tự click lại.",safe_reason(&v.reason)));}Ok(())
}
fn sleep_pump(ms:u64)->Result<()>{
    let end=Instant::now()+Duration::from_millis(ms);
    while Instant::now()<end{browser::pump()?;thread::sleep(Duration::from_millis(8));}Ok(())
}
#[derive(Clone)]
pub struct ViewDisplay{parents:[HWND;3],items:Rc<RefCell<[Option<Weak<View>>;3]>>,selected:Rc<Cell<Option<Page>>>}
impl ViewDisplay{
    fn new(parents:[HWND;3])->Self{Self{parents,items:Rc::new(RefCell::new([None,None,None])),selected:Rc::new(Cell::new(None))}}
    pub fn select(&self,p:Option<Page>)->Result<()>{
        self.selected.set(p);
        let items=self.items.borrow().clone();
        for (i,item) in items.iter().enumerate(){if let Some(v)=item.as_ref().and_then(Weak::upgrade){v.visible(p.is_some_and(|p|p as usize==i))?;}}
        Ok(())
    }
    pub fn resize(&self)->Result<()>{
        let items=self.items.borrow().clone();
        for(i,item)in items.iter().enumerate(){if let Some(v)=item.as_ref().and_then(Weak::upgrade){
            let mut r=windows::Win32::Foundation::RECT::default();unsafe{windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.parents[i],&mut r).map_err(msg)?;}
            v.bounds(r.right,r.bottom)?;
        }}Ok(())
    }
}
pub struct Views{
    env:Environment,parents:[HWND;3],items:[Option<Rc<View>>;3],
    display:ViewDisplay,root:PathBuf
}
impl Views{
    pub fn new(root:&Path,parents:[HWND;3])->Result<Self>{
        let env=Environment::create(&root.join("webview2-profile"))?;
        let mut s=Self{env,parents,items:[None,None,None],display:ViewDisplay::new(parents),root:root.into()};
        let print=s.ensure(Page::Print)?;
        // Preserve WebView2 site cookies and SSO between normal starts.
        print.navigate(browser::LOGIN)?;
        Ok(s)
    }
    pub fn display(&self)->ViewDisplay{self.display.clone()}
    pub fn browser_process_id(&self)->Result<u32>{self.get(Page::Print)?.browser_process_id()}
    pub fn generation(&self)->u64{self.env.signals().generation()}
    pub fn failed(&self)->bool{self.env.signals().failed()}
    pub fn authenticated(&self)->bool{self.items[0].as_ref().and_then(|v|v.source().ok()).is_some_and(|s|s.starts_with("https://wms-supra.winmart.vn/sft3/app/")&&!s.to_ascii_lowercase().contains("/login"))}
    pub fn ensure(&mut self,page:Page)->Result<&View>{
        let i=page as usize;
        if self.items[i].is_none(){let v=self.env.open(self.parents[i],page)?;
            let mut r=windows::Win32::Foundation::RECT::default();
            unsafe{windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.parents[i],&mut r).map_err(msg)?;}
            v.bounds(r.right,r.bottom)?;let v=Rc::new(v);self.display.items.borrow_mut()[i]=Some(Rc::downgrade(&v));self.items[i]=Some(v);self.display.select(self.display.selected.get())?;
        }
        self.items[i].as_deref().ok_or_else(||"WMS chưa sẵn sàng.".into())
    }
    fn get(&self,p:Page)->Result<&View>{self.items[p as usize].as_deref().ok_or_else(||"WMS chưa sẵn sàng.".into())}
    pub fn show(&mut self,p:Option<Page>)->Result<()>{
        if let Some(page)=p{self.ensure(page)?;}
        self.display.select(p)
    }
    pub fn resize(&self)->Result<()>{
        for (i,v) in self.items.iter().enumerate(){if let Some(v)=v{
            let mut r=windows::Win32::Foundation::RECT::default();unsafe{windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.parents[i],&mut r).map_err(msg)?;}
            v.bounds(r.right,r.bottom)?;
        }}Ok(())
    }
    pub fn reset_profile(&mut self)->Result<()>{
        self.items[1]=None;self.items[2]=None;
        let v=self.ensure(Page::Print)?;v.clear_profile(true)?;v.navigate(browser::LOGIN)
    }
    pub fn return_list(&mut self)->Result<()>{self.ensure(Page::Print)?.navigate(browser::LIST)}
    pub fn printer_view(&mut self)->Result<&View>{self.ensure(Page::Print)}
    pub fn set_idle(&self){
        for v in self.items.iter().flatten(){let _=v.active(false);}
        // Keep primary warm for the next scan. Secondary pages can sleep whenever hidden.
        for v in self.items[1..].iter().flatten(){let _=v.suspend_idle();}
    }
    pub fn sleep_all(&self){for v in self.items.iter().flatten(){let _=v.suspend_idle();}}
}
pub enum Decision{Print,Correct,Exit}
pub enum CorrectionDecision{Submit(u32,workflow::CorrectionReason),Back,Exit}
pub struct Confirmation{pub heading:String,pub count:String,pub can_print:bool,pub matches:Vec<Match>,pub all_skus:Vec<Match>}
pub trait Operator{
    fn status(&mut self,message:&str);
    fn confirm(&mut self,data:&Confirmation)->Decision;
    fn correction(&mut self,current:&str,all_skus:&[Match])->CorrectionDecision;
    fn verify_print(&mut self,message:&str)->bool;
}
pub struct Scan{so:String,watched:Vec<String>,started:Instant,audit:SkuAudit,matches:Vec<Match>,all_skus:Vec<Match>,total:u32,finished:bool,failure:Option<String>,next:Instant}
impl Scan{
    fn new(so:&str,watched:Vec<String>)->Self{Self{so:so.into(),watched,started:Instant::now(),audit:SkuAudit::default(),matches:vec![],all_skus:vec![],total:0,finished:false,failure:None,next:Instant::now()}}
    fn step(&mut self,view:&View,c:&AtomicBool)->Result<()>{
        cancel(c)?;
        if self.finished||self.failure.is_some()||Instant::now()<self.next{return Ok(());}
        if self.started.elapsed()>=Duration::from_secs(18){self.failure=Some("SKU_TIMEOUT".into());return Ok(());}
        self.next=Instant::now()+Duration::from_millis(140);
        if view.source().ok().as_deref()!=Some(browser::detail(&self.so)?.as_str()){return Ok(());}
        let raw=view.eval(&format!("window.__supraSkuAuditV1?.peek({},{}) || {{ok:false,reason:'SCRIPT_MISSING'}}",json!(self.so),json!(self.watched)));
        let p:SkuPage=match raw.and_then(decode){Ok(p)=>p,Err(_)=>return Ok(())};
        if !p.ok{
            match p.reason.as_str(){
                "SCRIPT_MISSING"=>{let _=view.eval(crate::WMS_SKU_JS);},
                "MAIN_TAB_NOT_SELECTED"=>{let _=view.eval(&format!("window.__supraSkuAuditV1?.activate({})",json!(self.so)));},
                "WRONG_SO_PAGE" if self.started.elapsed()<Duration::from_secs(6)=>{},
                "SKU_COLUMNS_CHANGED"|"PAGINATION_INVALID"|"SKU_ROW_INCOMPLETE"|"SKU_CELL_EMPTY"|"WRONG_SO_PAGE"=>{self.failure=Some(safe_reason(&p.reason).into());},
                _=>{}
            }return Ok(());
        }
        if p.page_size!=100{let _=view.eval(&format!("window.__supraSkuAuditV1?.page100({})",json!(self.so)));return Ok(());}
        if p.total<1||p.start<1||p.end<p.start{return Ok(());}
        if p.start<=self.total{return Ok(());}
        if p.all_skus.len()!=p.rows as usize||p.all_skus.iter().any(|m|!workflow::valid_code(&m.sku.to_uppercase(),1)){self.failure=Some("SKU_ROWS_MISMATCH".into());return Ok(());}
        match self.audit.accept(workflow::Page{size:p.page_size,start:p.start,end:p.end,rows:p.rows,total:p.total,last:p.last}){
            Ok(done)=>{self.total=p.end;self.matches.extend(p.matches);self.all_skus.extend(p.all_skus);self.finished=done;}
            Err(_)=>{self.failure=Some("PAGE_ROWS_MISMATCH".into());return Ok(());}
        }
        if !self.finished{
            let v:Action=match view.eval(&format!("window.__supraSkuAuditV1?.next({})",json!(self.so))).and_then(decode){Ok(v)=>v,Err(_)=>{self.failure=Some("NEXT_FAILED".into());return Ok(());}};
            if !v.ok{self.failure=Some("NEXT_FAILED".into());}
        }
        Ok(())
    }
}
fn print_peek(view:&View,so:&str)->Result<PrintPeek>{
    let v=view.eval(&format!("window.__supraTemChanV1?.peek({}) || {{ok:false,reason:'SCRIPT_MISSING'}}",json!(so)))?;
    let p:PrintPeek=decode(v)?;
    if p.reason=="SCRIPT_MISSING"{let _=view.eval(crate::WMS_PRINT_JS);}
    Ok(p)
}
fn still(views:&Views,generation:u64,c:&AtomicBool)->Result<()>{cancel(c)?;if views.failed()||views.generation()!=generation{return Err("Phiên WMS đã thay đổi. Xác nhận SUPRA SẴN SÀNG trước khi tiếp tục.".into());}Ok(())}
fn wait_print<F:Fn(&PrintPeek)->bool>(views:&Views,so:&str,generation:u64,c:&AtomicBool,mut scan:Option<&mut Scan>,stage:&str,seconds:u64,pred:F)->Result<PrintPeek>{
    let v=views.get(Page::Print)?;let start=Instant::now();let mut stable:Option<Instant>=None;
    while start.elapsed()<Duration::from_secs(seconds){
        still(views,generation,c)?;
        if let Some(s)=scan.as_deref_mut(){s.step(views.get(Page::Sku)?,c)?;}
        let seq=v.sequence();
        if let Ok(p)=print_peek(v,so){
            if p.ok&&p.order_type_known&&!p.order_type_even{return Err("DỪNG IN TEM · Loại đơn hàng xuất không phải Chẵn.".into());}
            if p.ok&&p.status_known&&!p.status_valid&&!p.gather_eligible{return Err("DỪNG IN TEM · Trạng thái SO không được phép xử lý.".into());}
            if p.ok&&p.print_failure{return Err("WSM hiển thị lỗi in. Không gửi thêm lệnh; kiểm tra trực tiếp WMS.".into());}
            if p.ok&&p.order_type_even&&!p.blocking_dialog&&pred(&p){
                if stable.is_some_and(|t|t.elapsed()>=Duration::from_millis(300)){still(views,generation,c)?;return Ok(p);}
                if stable.is_none(){stable=Some(Instant::now());}
            }else{stable=None;}
        }else{stable=None;}
        v.wait_change(seq,Duration::from_millis(350))?;
    }Err(format!("{stage} không đạt yêu cầu trong {seconds} giây. Kiểm tra WMS."))
}
fn handover_peek(v:&View,so:&str,q:u32)->Result<Handover>{decode(v.eval(&format!("window.__supraHandoverV1?.peek({},{q}) || {{ok:false}}",json!(so)))?)}
fn wait_handover<F:Fn(&Handover)->bool>(views:&Views,so:&str,q:u32,generation:u64,c:&AtomicBool,stage:&str,seconds:u64,pred:F)->Result<()>{
    let v=views.get(Page::Correction)?;let start=Instant::now();let mut stable:Option<Instant>=None;
    while start.elapsed()<Duration::from_secs(seconds){
        still(views,generation,c)?;let seq=v.sequence();
        if handover_peek(v,so,q).is_ok_and(|p|p.ok&&pred(&p)){
            if stable.is_some_and(|t|t.elapsed()>=Duration::from_millis(300)){still(views,generation,c)?;return Ok(());}
            if stable.is_none(){stable=Some(Instant::now());}
        }else{stable=None;}
        v.wait_change(seq,Duration::from_millis(350))?;
    }Err(format!("Không xác minh được bước sửa kiện {stage} trong WMS. Dừng tự động để tránh sửa nhầm SO."))
}
pub struct ReviewMarker{path:PathBuf}
impl ReviewMarker{
    pub fn new(root:&Path)->Self{Self{path:root.join("even-operation-review.lock")}}
    pub fn pending(&self)->bool{self.path.try_exists().unwrap_or(true)}
    fn mark(&self)->Result<()>{
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&self.path).map_err(storage)?;
        f.write_all(b"manual-review-required").map_err(storage)?;f.sync_all().map_err(storage)
    }
    pub fn clear(&self)->Result<()>{match fs::remove_file(&self.path){Ok(())=>Ok(()),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(storage(e))}}
}
fn correct(views:&mut Views,so:&str,q:u32,generation:u64,c:&AtomicBool,marker:&ReviewMarker)->Result<()>{
    still(views,generation,c)?;
    let v=views.ensure(Page::Correction)?;v.active(true)?;v.navigate(browser::CORRECTION)?;
    macro_rules! wait {($s:expr,$t:expr,$p:expr)=>{wait_handover(views,so,q,generation,c,$s,$t,$p)?;}}
    macro_rules! act {($a:expr)=>{{still(views,generation,c)?;perform(views.get(Page::Correction)?,"__supraHandoverV1",$a,so,Some(q))?;}}}
    wait!("SEARCH_READY",30,|p|p.search_input_count==1&&p.search_button_count==1);
    act!("SEARCH_INPUT");wait!("SO_READBACK",8,|p|p.search_value_matches);
    act!("SEARCH_CLICK");wait!("EXACT_SO_ROW",25,|p|p.row_count==1&&p.row_action_count==1);
    act!("OPEN_UPDATE");wait!("UPDATE_DIALOG",15,|p|p.update_dialog_count==1&&p.quantity_input_count==1);
    act!("SET_QUANTITY");wait!("QUANTITY_READBACK",8,|p|p.quantity_matches&&p.update_button_count==1);
    still(views,generation,c)?;marker.mark()?;
    act!("UPDATE");wait!("CONFIRMATION",15,|p|p.confirm_dialog_count==1&&p.confirm_yes_count==1);
    act!("CONFIRM_YES");wait!("CONFIRM_CLOSED",20,|p|p.confirm_dialog_count==0&&p.update_dialog_count==0);
    let v=views.get(Page::Correction)?;v.active(false)?;let _=v.suspend_idle();Ok(())
}
/// HTTP worker never takes a COM or HWND object; only local paths/validated SO.
pub fn gather_worker(root:PathBuf,operation:GatherOperation,c:Arc<AtomicBool>)->Result<Option<String>>{
    let(tx,rx)=mpsc::channel();
    thread::spawn(move||{let result=(||{
        let g=Gather::new(root).map_err(msg)?;
        match operation{
            GatherOperation::Startup=>g.startup(&c).map(|_|None).map_err(msg),
            GatherOperation::Login=>g.login(&c).map(|_|None).map_err(msg),
            GatherOperation::Logout=>g.logout(&c).map(|_|None).map_err(msg),
            GatherOperation::Order(so)=>match g.run(&so,&c){
                Ok(())=>Ok(None),
                Err(Failure::Uncertain(reason))=>Ok(Some(reason)),
                Err(e)=>Err(msg(e))
            }
        }
    })();let _=tx.send(result);});
    // Even if a user cancels, do not return until the HTTP worker releases its operation lock.
    loop{match rx.try_recv(){Ok(v)=>return v,Err(mpsc::TryRecvError::Disconnected)=>return Err("Tiến trình tập kết đã dừng.".into()),Err(mpsc::TryRecvError::Empty)=>{}}
        browser::pump()?;thread::sleep(Duration::from_millis(15));
    }
}
pub enum GatherOperation{Startup,Login,Logout,Order(String)}
pub fn run(views:&mut Views,so:&str,generation:u64,c:Arc<AtomicBool>,operator:&mut impl Operator)->Result<()>{
    let marker=ReviewMarker::new(&views.root);
    if marker.pending(){return Err("Thao tác trước chưa được xác minh. Kiểm tra WMS trước khi mở khóa.".into());}
    if !workflow::valid_so(so){return Err("Mã SO không hợp lệ (5–50 ký tự A-Z, số, _ hoặc -).".into());}
    let result=run_inner(views,so,generation,c,operator,&marker);
    views.set_idle();
    if result.is_err()&&marker.pending(){operator.status("CẢNH BÁO · Có thể đã gửi lệnh. Kiểm tra WMS trước khi mở khóa.");}
    result
}
fn run_inner(views:&mut Views,so:&str,generation:u64,c:Arc<AtomicBool>,op:&mut impl Operator,marker:&ReviewMarker)->Result<()>{
    let root=views.root.clone();let sessions=Sessions::new(root.clone());let mut store=BusinessStore::new(root.clone());
    let mut pending:Option<(String,u32,workflow::CorrectionReason)>=None;
    let mut gathered=false;let mut reuse_print=false;
    loop{
        still(views,generation,&c)?;
        op.status("ĐANG KIỂM TRA SO · Chưa in tem");
        let url=browser::detail(so)?;
        let v=views.ensure(Page::Print)?;v.active(true)?;if !reuse_print{v.navigate(&url)?;}reuse_print=false;
        // No SKU scan or business mutation before the order-type/status gate.
        let p=wait_print(views,so,generation,&c,None,"Xác minh Loại đơn hàng xuất và Trạng thái",30,|p|p.status_known&&(p.status_valid||p.gather_eligible))?;
        let gather_pending=sessions.pending(so).map_err(storage)?;
        if p.status_valid&&gather_pending{sessions.confirm_pending(so).map_err(storage)?;}
        if !p.status_valid&&gather_pending{return Err("SO có kết quả tập kết chưa xác minh. Kiểm tra trực tiếp WMS trước khi xử lý lại.".into());}
        if !p.status_valid&&p.gather_eligible&&!gathered{
            op.status("ĐANG TẬP KẾT · Chưa in tem");
            let uncertain=gather_worker(root.clone(),GatherOperation::Order(so.into()),c.clone())?;
            if !sessions.pending(so).map_err(storage)?{return Err("Không có dấu xác nhận lượt tập kết. Kiểm tra WMS trước khi tiếp tục.".into());}
            if uncertain.is_some(){op.status("PHẢN HỒI CHƯA RÕ · Đang đối chiếu WMS, không gửi lại");}
            still(views,generation,&c)?;
            views.get(Page::Print)?.navigate(&url)?;
            let verified=wait_print(views,so,generation,&c,None,"Xác minh trạng thái sau tập kết",30,|p|p.status_valid&&p.tab_ready&&p.sku_known);
            if verified.is_err(){
                return Err(match uncertain{
                    Some(reason)=>format!("{reason}. Chưa xác minh được trạng thái SO. Kiểm tra WMS, không tập kết lại."),
                    None=>"Đã gửi tập kết nhưng chưa xác minh được trạng thái. Kiểm tra WMS, không tập kết lại.".into()
                });
            }
            sessions.confirm_pending(so).map_err(storage)?;gathered=true;reuse_print=true;continue;
        }
        if !p.status_valid{return Err("SO chưa có trạng thái 'Đã lưu trữ hàng sau đóng gói'.".into());}
        let p=wait_print(views,so,generation,&c,None,"Kiểm tra dữ liệu SO",25,|p|p.status_valid&&p.tab_ready&&p.sku_known)?;
        if p.sku_count<1{return Err("Không xác minh được Tổng SKU từ WMS.".into());}
        let v=views.ensure(Page::Sku)?;v.active(true)?;v.navigate(&url)?;
        let mut watch=store::read_watch(&root).map_err(storage)?;
        let mut scan=Scan::new(so,watch.iter().map(|x|x.sku.clone()).collect());
        still(views,generation,&c)?;
        perform(views.get(Page::Print)?,"__supraTemChanV1","TAB",so,None)?;
        wait_print(views,so,generation,&c,Some(&mut scan),"Mở THÔNG TIN KIỆN HÀNG",15,|p|p.tab_selected)?;
        wait_print(views,so,generation,&c,Some(&mut scan),"WMS ổn định / nút in kiện hàng",25,|p|p.status_valid&&p.tab_selected&&p.print_count==1)?;
        still(views,generation,&c)?;
        perform(views.get(Page::Print)?,"__supraTemChanV1","OPEN_PRINT",so,None)?;
        let p=wait_print(views,so,generation,&c,Some(&mut scan),"Mở Tùy chọn in nhãn",15,|p|p.dialog_open)?;
        if let Some((before,quantity,reason))=pending.take(){
            if !p.printable()||p.total!=quantity{return Err("WMS chưa xác nhận số kiện vừa sửa. Hãy kiểm tra lại trên WMS; không tự in tem.".into());}
            store.append_correction(&Correction{id:uuid::Uuid::new_v4().simple().to_string(),so:so.into(),corrected_at:now(),before_count:before,after_count:quantity,reason:reason.summary(),affected_skus:reason.skus}).map_err(|_|"WMS đã sửa kiện nhưng không lưu được lịch sử. Kiểm tra dữ liệu máy trước khi xử lý tiếp.".to_owned())?;
            marker.clear()?;
        }
        op.status("ĐANG KIỂM TRA SKU · Chưa in tem");
        while !scan.finished&&scan.failure.is_none(){still(views,generation,&c)?;scan.step(views.get(Page::Sku)?,&c)?;sleep_pump(60)?;}
        if !scan.finished||scan.total==0||scan.all_skus.len()!=scan.total as usize{return Err("Không hoàn tất kiểm tra SKU. Quét lại SO để thử lại; chưa gửi lệnh in.".into());}
        let current_watch=store::read_watch(&root).map_err(storage)?;
        let mut current_codes=current_watch.iter().map(|x|x.sku.clone()).collect::<Vec<_>>();
        let mut initial_codes=scan.watched.clone();current_codes.sort();initial_codes.sort();
        if current_codes!=initial_codes{return Err("Danh sách SKU đã thay đổi trong lúc kiểm tra. Quét lại SO để đối chiếu danh sách mới; chưa in tem.".into());}
        let names=scan.matches.iter().map(|m|(m.sku.clone(),m.product_name.clone())).collect::<Vec<_>>();
        // Reload before learning to avoid clobbering edits performed on another tab.
        watch=store::read_watch(&root).map_err(storage)?;
        if store::learn_names(&mut watch,&names,&now()).map_err(storage)?{store::write_watch(&root,&watch).map_err(storage)?;}
        let v=views.get(Page::Sku)?;v.active(false)?;let _=v.suspend_idle();
        let raw=if p.finish_raw.trim().is_empty(){"KHÔNG ĐỌC ĐƯỢC".into()}else{p.finish_raw.trim().to_string()};
        let count=if p.range_valid{format!("{:02} KIỆN",p.total)}else{format!("{raw} KIỆN")};
        let can_print=p.printable();
        let heading=if can_print{"XÁC NHẬN SỐ KIỆN"}else if raw.contains('.')||raw.contains(','){"SỐ KIỆN THẬP PHÂN KHÔNG HỢP LỆ"}else{"SỐ KIỆN / PHẠM VI KHÔNG HỢP LỆ"};
        let data=Confirmation{heading:heading.into(),count:count.clone(),can_print,matches:scan.matches,all_skus:scan.all_skus};
        let confirmed_at=if can_print&&workflow::auto_print(p.cartons(),scan.finished,data.matches.len()){
            op.status("1 SKU · 1 KIỆN · Không có SKU cảnh báo · Tự động in tem");Some(now())
        }else{loop{
            still(views,generation,&c)?;
            match op.confirm(&data){
                Decision::Exit=>{op.status("ĐÃ THOÁT · Không gửi lệnh in");return Ok(());}
                Decision::Correct=>{
                    if store.print_progress(so).map_err(storage)?.is_some_and(|v|v.pending.is_some()||(v.sent>0&&v.sent<v.total)){
                        return Err("SO còn lượt in dở/chưa xác minh. Không sửa số kiện cho đến khi đối chiếu xong.".into());
                    }
                    match op.correction(&count,&data.all_skus){
                    CorrectionDecision::Back=>continue,
                    CorrectionDecision::Exit=>{op.status("ĐÃ THOÁT · Không sửa / in tem");return Ok(());}
                    CorrectionDecision::Submit(q,reason)=>{
                        let available=data.all_skus.iter().map(|m|m.sku.to_uppercase()).collect::<std::collections::HashSet<_>>();
                        if !reason.valid(q)||reason.skus.iter().any(|s|!available.contains(s)){return Err("Số kiện hoặc SKU/lý do sửa không hợp lệ.".into());}
                        let before=if p.total>0{p.total.to_string()}else if p.finish_raw.trim().is_empty(){"Không đọc được".into()}else{p.finish_raw.trim().into()};
                        pending=Some((before,q,reason));
                        op.status("ĐANG SỬA KIỆN · Chưa in tem");
                        let guard=print_peek(views.get(Page::Print)?,so)?;
                        if !guard.ok||!guard.order_type_even||!guard.status_valid{return Err("DỪNG · Loại đơn hoặc trạng thái SO đã thay đổi; không sửa kiện.".into());}
                        correct(views,so,q,generation,&c,marker)?;
                        break None;
                    }
                }},
                Decision::Print=>{if !can_print{return Err("Số kiện/phạm vi WMS không hợp lệ. Không in.".into());}break Some(now());}
            }
        }};
        if confirmed_at.is_none(){continue;}
        still(views,generation,&c)?;
        let readback=print_peek(views.get(Page::Print)?,so)?;
        if !readback.ok||readback.blocking_dialog||readback.print_failure||!readback.order_type_even||!readback.status_valid||!readback.sku_known||!readback.dialog_open||!readback.printable()||readback.cartons()!=p.cartons(){
            return Err("WMS thay đổi sau khi xác nhận; dừng trước lệnh in.".into());
        }
        still(views,generation,&c)?;
        let mut current_codes=store::read_watch(&root).map_err(storage)?.into_iter().map(|r|r.sku).collect::<Vec<_>>();current_codes.sort();
        if current_codes!=initial_codes{return Err("Danh sách SKU vừa thay đổi. Quét lại SO trước khi in.".into());}
        let total=readback.total;
        let previous=store.print_progress(so).map_err(storage)?;
        let mut progress=match previous{
            Some(mut v)=>{
                if let Some(row)=v.pending.clone(){
                    if store.batch_saved(&row).map_err(storage)?{
                        v.sent=row.batch.as_ref().ok_or("Thiếu phạm vi lượt in.")?.finish;v.pending=None;store.save_print_progress(&v).map_err(storage)?;
                    }else{
                        let b=row.batch.as_ref().ok_or("Thiếu phạm vi lượt in.")?;
                        if op.verify_print(&format!("SO {so}: lượt kiện {}–{} chưa rõ kết quả. Chỉ chọn Có nếu đã kiểm tra WMS/máy in và xác nhận toàn bộ lượt này đã được gửi thành công. Không tự gửi lại.",b.begin,b.finish)){
                            store.append_print(&row).map_err(storage)?;v.sent=b.finish;v.pending=None;store.save_print_progress(&v).map_err(storage)?;
                        }else if op.verify_print(&format!("Chỉ chọn Có nếu đã xác minh KHÔNG có lệnh in nào được tiếp nhận cho kiện {}–{}. Cho phép gửi lượt này sau khi xác nhận tiếp tục?",b.begin,b.finish)){
                            v.pending=None;store.save_print_progress(&v).map_err(storage)?;
                        }else{return Err("Chưa xác minh được lượt trước. Không gửi lại lệnh in.".into());}
                    }
                }
                if v.sent==v.total{
                    if !op.verify_print(&format!("SO {so} đã hoàn tất {} kiện theo lịch sử. Xác nhận chủ động in lại toàn bộ?",v.total)){return Ok(());}
                    PrintProgress{so:so.into(),attempt:uuid::Uuid::new_v4().simple().to_string(),total,sent:0,pending:None}
                }else{
                    if v.total!=total{return Err("Tổng kiện đã thay đổi so với lượt in dở. Kiểm tra WMS; không tự tiếp tục.".into());}
                    if !op.verify_print(&format!("SO {so}: đã xác nhận {}/{} kiện. Tiếp tục từ kiện {}?",v.sent,total,v.sent+1)){return Ok(());}
                    v
                }
            }
            None=>{
                if store.historical_so(so).map_err(storage)?&&!op.verify_print(&format!("SO {so} có lịch sử in từ trước, không có tiến độ từng lượt. Đã đối chiếu thực tế và xác nhận in lại toàn bộ?")){return Ok(());}
                PrintProgress{so:so.into(),attempt:uuid::Uuid::new_v4().simple().to_string(),total,sent:0,pending:None}
            }
        };
        store.save_print_progress(&progress).map_err(storage)?;
        while let Some((begin,finish))=workflow::next_batch(total,progress.sent){
            still(views,generation,&c)?;
            let batch=json!({"begin":begin,"finish":finish,"total":total});
            let stage=format!("ĐANG IN · Lượt {}/{} · Kiện {begin}–{finish} · Đã gửi {}/{}",(begin-1)/100+1,workflow::batch_count(total),progress.sent,total);
            op.status(&stage);
            let v=views.get(Page::Print)?;
            let peek=print_peek(v,so)?;
            if !peek.dialog_open{
                wait_print(views,so,generation,&c,None,"Nút in kiện hàng",25,|p|p.status_valid&&p.tab_selected&&p.print_count==1&&!p.dialog_open)?;
                still(views,generation,&c)?;
                perform(v,"__supraTemChanV1","OPEN_PRINT",so,None)?;
                wait_print(views,so,generation,&c,None,"Mở lại Tùy chọn in nhãn",15,|p|p.dialog_open&&p.range_valid&&p.total==total)?;
            }
            still(views,generation,&c)?;
            let current=print_peek(v,so)?;
            // Preserve the pre-existing one-click path when WMS already has the exact range.
            if !(current.range_valid&&current.total==total&&current.begin==begin&&current.finish==finish){
                let set:Action=decode(v.eval(&format!("window.__supraTemChanV1?.perform('SET_BATCH',{}, {}) || {{ok:false}}",json!(so),batch))?)?;
                if !set.ok{return Err("Không điền được phạm vi in. Chưa gửi lượt này.".into());}
            }
            wait_print(views,so,generation,&c,None,"Đối chiếu phạm vi in",15,|p|p.status_valid&&p.tab_selected&&p.sku_known&&p.sku_count==readback.sku_count&&p.dialog_open&&p.range_valid&&p.total==total&&p.begin==begin&&p.finish==finish)?;
            still(views,generation,&c)?;
            let mut codes=store::read_watch(&root).map_err(storage)?.into_iter().map(|r|r.sku).collect::<Vec<_>>();codes.sort();
            if codes!=initial_codes{return Err("Danh sách SKU thay đổi. Dừng trước lượt tiếp theo.".into());}
            let mut row=PrintEntry{confirmed_at:now(),so:so.into(),cartons:finish-begin+1,batch:Some(PrintBatch{attempt:progress.attempt.clone(),total,begin,finish})};
            // Persist intent before the single non-idempotent dispatch. Never replay an uncertain intent.
            progress.pending=Some(row.clone());store.save_print_progress(&progress).map_err(storage)?;
            marker.mark()?;
            still(views,generation,&c)?;
            let action:Action=decode(v.eval(&format!("window.__supraTemChanV1?.perform('PRINT_LABEL',{}, {}) || {{ok:false}}",json!(so),batch))?)?;
            if !action.ok{return Err(format!("Không xác nhận được lượt in ({}). Kiểm tra WMS trước khi tiếp tục.",safe_reason(&action.reason)));}
            // A closed exact dialog is the existing UI completion signal, not physical printer acknowledgement.
            wait_print(views,so,generation,&c,None,"WMS xác nhận đóng hộp thoại",25,|p|p.status_valid&&p.tab_selected&&!p.dialog_open)?;
            row.confirmed_at=now();progress.pending=Some(row.clone());store.save_print_progress(&progress).map_err(storage)?;
            store.append_print(&row).map_err(|_|"Đã gửi lệnh in nhưng không lưu được lịch sử. Kiểm tra dữ liệu máy.".to_owned())?;
            progress.sent=finish;progress.pending=None;store.save_print_progress(&progress).map_err(storage)?;
            marker.clear()?;
        }
        op.status("HOÀN TẤT GỬI LỆNH IN · Chưa xác minh tem vật lý.");
        return Ok(());
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn durable_review(){
    let d=tempfile::tempdir().unwrap();let m=ReviewMarker::new(d.path());assert!(!m.pending());m.mark().unwrap();assert!(ReviewMarker::new(d.path()).pending());assert!(m.mark().is_err());m.clear().unwrap();assert!(!m.pending());
}#[test]fn single_sku_multiple_cartons(){
    let p:PrintPeek=serde_json::from_value(json!({"rangeValid":true,"fullRange":true,"skuCount":1,"begin":1,"finish":2,"total":2})).unwrap();assert!(p.printable());
    let capped:PrintPeek=serde_json::from_value(json!({"rangeValid":true,"fullRange":false,"skuCount":1,"begin":1,"finish":100,"total":201})).unwrap();assert!(capped.printable());
    let wrong:PrintPeek=serde_json::from_value(json!({"rangeValid":true,"fullRange":false,"skuCount":1,"begin":1,"finish":99,"total":201})).unwrap();assert!(!wrong.printable());
}}
