//! Dynamic WMS printer selection and exact persisted readback.
use crate::{browser::{self,View},engine::Result};
use serde::Deserialize;
use serde_json::{Value,json};
use std::{time::{Instant,Duration},thread,sync::atomic::{AtomicBool,Ordering}};
#[derive(Default,Deserialize)]
#[serde(default,rename_all="camelCase")]
struct Peek{
    ok:bool,reason:String,printer_dialog:bool,field_ready:bool,blocking_dialog_count:u32,current_printer:String,
    account_trigger_count:u32,settings_visible:bool,options_expanded:bool,choice_visible:bool,options:Vec<String>,
    option_count:u32,scan_done:bool,confirm_enabled:bool,close_enabled:bool
}
#[derive(Default,Deserialize)]
#[serde(default)]struct Action{ok:bool,reason:String}
fn safe(s:&str)->&str{if s.len()<=80&&!s.is_empty()&&s.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'_'){s}else{"WMS_NOT_READY"}}
fn active(c:&AtomicBool)->Result<()>{if c.load(Ordering::Acquire){Err("Đã hủy chọn máy in. Ô SO vẫn bị khóa.".into())}else{Ok(())}}
fn pause(ms:u64,c:&AtomicBool)->Result<()>{
    let end=Instant::now()+Duration::from_millis(ms);
    while Instant::now()<end{active(c)?;browser::pump()?;thread::sleep(Duration::from_millis(10));}Ok(())
}
fn peek(v:&View,target:&str)->Result<Peek>{
    let raw=v.eval(&format!("window.__supraPrinterV1?.peek({}) || {{ok:false,reason:'NO_PRINTER_SCRIPT'}}",json!(target)))?;
    let p:Peek=serde_json::from_value(raw).map_err(|_|"Không đọc được trạng thái máy in.".to_string())?;
    if p.reason=="NO_PRINTER_SCRIPT"{let _=v.eval(crate::WMS_PRINTER_JS);}Ok(p)
}
fn action(v:&View,c:&AtomicBool,a:&str,target:&str)->Result<()>{
    active(c)?;
    let r:Action=serde_json::from_value(v.eval(&format!("window.__supraPrinterV1?.perform({},{}) || {{ok:false,reason:'NO_PRINTER_SCRIPT'}}",json!(a),json!(target)))?).map_err(|_|"Không xác nhận được thao tác máy in.".to_string())?;
    active(c)?;if !r.ok{return Err(format!("{a}: {}",safe(&r.reason)));}Ok(())
}
fn wait<F:Fn(&Peek)->bool>(v:&View,c:&AtomicBool,sec:u64,target:&str,stage:&str,pred:F)->Result<Peek>{
    let start=Instant::now();
    while start.elapsed()<Duration::from_secs(sec){
        active(c)?;let sequence=v.sequence();
        if let Ok(p)=peek(v,target){if p.ok&&pred(&p){return Ok(p);}}
        v.wait_change(sequence,Duration::from_millis(450))?;
    }Err(stage.into())
}
fn expand(v:&View,c:&AtomicBool)->Result<()>{
    if peek(v,"").is_ok_and(|p|p.printer_dialog&&p.options_expanded&&p.option_count>0){return Ok(());}
    active(c)?;
    let t=v.eval("window.__supraPrinterV1?.pointerTarget('EXPAND') || {ok:false,reason:'NO_PRINTER_SCRIPT'}")?;
    if t.get("ok").and_then(Value::as_bool)==Some(true){
        let x=t.get("x").and_then(Value::as_f64).ok_or_else(||"Không xác định điểm chọn máy in.".to_string())?;
        let y=t.get("y").and_then(Value::as_f64).ok_or_else(||"Không xác định điểm chọn máy in.".to_string())?;
        v.printer_pointer(x,y)?;
        for _ in 0..5{pause(250,c)?;if peek(v,"").is_ok_and(|p|p.options_expanded&&p.option_count>0){return Ok(());}}
    }else if t.get("reason").and_then(Value::as_str)!=Some("NATIVE_SELECT"){return Err("Không nhận diện được ô chọn máy in WMS.".into());}
    action(v,c,"EXPAND","")?;
    for _ in 0..5{pause(250,c)?;if peek(v,"").is_ok_and(|p|p.options_expanded&&p.option_count>0){return Ok(());}}
    Err("Không mở được danh sách máy in WMS.".into())
}
pub trait Operator{fn progress(&mut self,s:&str);fn choose(&mut self,options:&[String],previous:&str)->Option<String>;}
pub fn select(v:&View,c:&AtomicBool,ui:&mut impl Operator)->Result<String>{
    v.active(true)?;
    let result=select_inner(v,c,ui);
    let _=v.active(false);
    result
}
fn select_inner(v:&View,c:&AtomicBool,ui:&mut impl Operator)->Result<String>{
    ui.progress("Chờ đăng nhập WMS và mở trang nghiệp vụ.");
    let mut redirects=0;let mut last=Instant::now()-Duration::from_secs(5);
    loop{
        active(c)?;
        if peek(v,"").is_ok_and(|p|p.ok&&p.account_trigger_count==1){break;}
        if redirects<3&&last.elapsed()>Duration::from_secs(3)&&v.source().is_ok_and(|s|s.starts_with("https://wms-supra.winmart.vn/sft3/app/")&&s!=browser::LIST){
            if v.eval("!!document.querySelector('mat-toolbar#app-header app-header > button.mat-menu-trigger.m-r-5')").ok()==Some(Value::Bool(true)){
                v.navigate(browser::LIST)?;redirects+=1;last=Instant::now();
            }
        }
        pause(1000,c)?;
    }
    ui.progress("WMS đã sẵn sàng. Mở Thiết lập máy in.");
    let p=wait(v,c,25,"","WMS đang có hộp thoại khác chưa được đóng",|p|p.account_trigger_count==1&&(p.printer_dialog||p.blocking_dialog_count==0))?;
    if !p.printer_dialog{action(v,c,"ACCOUNT_OPEN","")?;wait(v,c,12,"","Không thấy lệnh Thiết lập máy in",|p|p.settings_visible)?;action(v,c,"PRINTER_MENU","")?;}
    let opened=wait(v,c,15,"","Hộp thoại chọn máy in chưa sẵn sàng",|p|p.printer_dialog&&p.field_ready)?;
    let previous=opened.current_printer;
    ui.progress("Đang mở danh sách máy in từ ô chọn WMS.");
    expand(v,c)?;
    wait(v,c,15,"","Không đọc được danh sách máy in WMS",|p|p.printer_dialog&&p.options_expanded&&p.option_count>0)?;
    ui.progress("Đang quét toàn bộ danh sách máy in.");
    let mut scanned=None;
    for _ in 0..90{active(c)?;let p=peek(v,"")?;if !p.ok||!p.printer_dialog{return Err("Hộp thoại máy in bị đóng trong lúc quét.".into());}
        if p.scan_done{scanned=Some(p);break;}
        action(v,c,"SCAN_NEXT","")?;pause(125,c)?;
    }
    let scanned=scanned.filter(|p|!p.options.is_empty()&&p.option_count<=300&&p.options.len()==p.option_count as usize).ok_or_else(||"Không quét được đầy đủ danh sách máy in WMS.".to_string())?;
    ui.progress(&format!("Đã đọc {} máy in. Chờ người dùng lựa chọn.",scanned.options.len()));
    let choice=ui.choose(&scanned.options,&previous).ok_or_else(||"Chưa chọn máy in.".to_string())?;
    if !scanned.options.contains(&choice){return Err("Máy in không thuộc danh sách vừa quét.".into());}
    active(c)?;ui.progress(&format!("Đang chọn và xác minh: {choice}"));
    expand(v,c)?;wait(v,c,12,"","Không mở lại được danh sách sau khi chọn máy in",|p|p.printer_dialog&&p.options_expanded&&p.option_count>0)?;
    action(v,c,"SCAN_RESET","")?;
    let mut found=false;
    for _ in 0..90{active(c)?;if peek(v,&choice)?.choice_visible{found=true;break;}action(v,c,"SCAN_NEXT","")?;pause(150,c)?;}
    if !found{return Err("Không tìm lại được máy in trong danh sách WMS.".into());}
    action(v,c,"PICK",&choice)?;
    wait(v,c,10,"","WMS chưa nhận giá trị máy in vừa chọn",|p|p.printer_dialog&&p.current_printer==choice)?;
    if choice!=previous{
        wait(v,c,8,"","Nút Xác nhận chưa cho phép thao tác",|p|p.confirm_enabled)?;
        action(v,c,"CONFIRM",&choice)?;
        wait(v,c,15,"","WMS chưa đóng hộp thoại sau khi xác nhận",|p|!p.printer_dialog)?;
        wait(v,c,15,"","WMS chưa sẵn sàng để kiểm tra lại máy in",|p|p.account_trigger_count==1)?;
        action(v,c,"ACCOUNT_OPEN","")?;wait(v,c,10,"","Menu thiết lập máy in chưa sẵn sàng",|p|p.settings_visible)?;
        action(v,c,"PRINTER_MENU","")?;
        let p=wait(v,c,12,"","Không đọc lại được máy in sau khi xác nhận",|p|p.printer_dialog&&p.field_ready)?;
        if p.current_printer!=choice{return Err("Máy in WMS chưa lưu đúng lựa chọn.".into());}
    }
    wait(v,c,12,"","Nút Đóng của hộp thoại máy in không khả dụng",|p|p.printer_dialog&&p.current_printer==choice&&p.close_enabled)?;
    action(v,c,"CLOSE",&choice)?;wait(v,c,12,"","Hộp thoại máy in chưa được đóng",|p|!p.printer_dialog)?;
    ui.progress(&format!("Đã xác minh máy in: {choice}"));Ok(choice)
}

// Reuse verified selectors; never choose a printer or confirm on the user's behalf.
// 0=initial, 1=account menu requested, 2=printer dialog requested, 3=done.
pub fn open_setup_step(v:&View,stage:&mut u8)->Result<bool>{
    let p=peek(v,"")?;
    if !p.ok{return Ok(false);}
    if p.printer_dialog&&p.field_ready{*stage=3;return Ok(true);}
    if p.printer_dialog||p.blocking_dialog_count!=0{return Ok(false);}
    let c=AtomicBool::new(false);
    if *stage<2&&p.settings_visible{action(v,&c,"PRINTER_MENU","")?;*stage=2;}
    else if *stage==0&&p.account_trigger_count==1{action(v,&c,"ACCOUNT_OPEN","")?;*stage=1;}
    Ok(false)
}
