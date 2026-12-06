//! Native Win32 widgets and dialogs; no HTML UI runtime.
use std::{cell::{Cell,RefCell},collections::{HashMap,VecDeque},ffi::c_void,path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering}}};
use chrono::{Datelike,NaiveDate,Local};
use windows::{core::{PCWSTR,PWSTR},Win32::{
    Foundation::{HWND,HINSTANCE,WPARAM,LPARAM,LRESULT,RECT,COLORREF,SYSTEMTIME},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{WindowsAndMessaging::*,Controls::*,Controls::Dialogs::*,HiDpi::GetDpiForWindow,Input::KeyboardAndMouse::{EnableWindow,IsWindowEnabled,SetFocus,GetFocus,VK_RETURN,VK_ESCAPE}}
}};
pub type Result<T>=std::result::Result<T,String>;
pub const MAIN_CLASS:&str="SupraEvenAgentMainV2";
const MODAL_CLASS:&str="SupraEvenAgentDialogV2";
pub const NAV_BASE:u16=100;pub const STOP:u16=203;pub const WEB_STOP:u16=225;
pub const OK:u16=900;pub const BACK:u16=901;pub const EXIT:u16=902;pub const MODAL_LIST:u16=905;
pub const SO:u16=200;pub const SKU_GRID:u16=310;pub const HISTORY_DATE:u16=320;
pub const COLOR_NAVY:u32=0x1a2b45;pub const COLOR_BG:u32=0xf7f9fc;pub const COLOR_BLUE:u32=0x1e66af;
pub const COLOR_GREEN:u32=0x17844b;pub const COLOR_RED:u32=0xb13131;pub const COLOR_GRAY:u32=0x646e78;
fn color(rgb:u32)->COLORREF{COLORREF(((rgb>>16)&255)|(rgb&0xff00)|((rgb&255)<<16))}
pub fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn instance()->Result<HINSTANCE>{unsafe{GetModuleHandleW(None).map(|m|HINSTANCE(m.0)).map_err(|e|e.to_string())}}
fn failure(e:impl std::fmt::Display)->String{e.to_string()}
#[derive(Clone,Copy,Debug)]pub enum Event{Command(u16),Resize,Tick(usize),Close}
thread_local!{
    static EVENTS:RefCell<VecDeque<Event>>=RefCell::new(VecDeque::new());
    static BUSY:Cell<bool>=const{Cell::new(false)};
    static CANCEL:RefCell<Option<Arc<AtomicBool>>>=const{RefCell::new(None)};
    static MODAL_RESULT:Cell<i32>=const{Cell::new(-1)};
    static ACTIVE_NAV:Cell<u16>=const{Cell::new(NAV_BASE)};
    static FONTS:RefCell<HashMap<(u32,i32,bool),HFONT>>=RefCell::new(HashMap::new());
    static AUX:RefCell<Option<Box<dyn FnMut(u16)>>>=RefCell::new(None);
    static TOAST:Cell<HWND>=const{Cell::new(HWND(std::ptr::null_mut()))};
    static BRUSHES:RefCell<HashMap<u32,HBRUSH>>=RefCell::new(HashMap::new());
    static BG:Cell<HBRUSH>=const{Cell::new(HBRUSH(std::ptr::null_mut()))};
    static EDIT_FRAMES:RefCell<HashMap<usize,HWND>>=RefCell::new(HashMap::new());
}
fn enqueue(event:Event){EVENTS.with(|q|q.borrow_mut().push_back(event));}
pub fn event()->Option<Event>{EVENTS.with(|q|q.borrow_mut().pop_front())}
pub fn discard_commands(){EVENTS.with(|q|q.borrow_mut().retain(|e|!matches!(e,Event::Command(_))));}
pub fn busy(v:bool,cancel:Option<Arc<AtomicBool>>){BUSY.with(|x|x.set(v));CANCEL.with(|x|*x.borrow_mut()=cancel);}
pub fn active_nav(id:u16){ACTIVE_NAV.with(|x|x.set(id));}
pub fn auxiliary(handler:Option<Box<dyn FnMut(u16)>>){AUX.with(|a|*a.borrow_mut()=handler);}
fn dispatch_aux(id:u16){
    let handler=AUX.with(|a|a.borrow_mut().take());
    if let Some(mut h)=handler{h(id);AUX.with(|a|*a.borrow_mut()=Some(h));}
}
fn close_toast(owner:HWND){
    unsafe{let _=KillTimer(Some(owner),99);}
    TOAST.with(|t|{let h=t.replace(HWND::default());if !h.0.is_null(){unsafe{let _=DestroyWindow(h);}}});
}
pub fn toast(owner:HWND,message:&str){
    close_toast(owner);
    let c=wide(MODAL_CLASS);let t=wide("");let w=scale(owner,410);let h=scale(owner,96);
    let mut area=RECT::default();
    unsafe{let _=SystemParametersInfoW(SPI_GETWORKAREA,0,Some((&mut area as *mut RECT).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));}
    if area.right<=area.left{return;}
    let Ok(instance)=instance()else{return;};
    let Ok(win)=(unsafe{CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_POPUP|WS_BORDER,
        area.right-w-16,area.bottom-h-16,w,h,Some(owner),None,Some(instance),None)})else{return;};
    if let Ok(label)=label(win,message,914,11,true,false){
        set_rect(label,scale(owner,12),scale(owner,8),w-scale(owner,24),h-scale(owner,18));show(label,true);
    }
    unsafe{let _=ShowWindow(win,SW_SHOWNOACTIVATE);SetTimer(Some(owner),99,5000,None);}
    TOAST.with(|t|t.set(win));
}
pub fn request_stop(owner:HWND){
    CANCEL.with(|c|{if let Some(c)=c.borrow().as_ref(){c.store(true,Ordering::Release);}});
    toast(owner,"ĐÃ YÊU CẦU DỪNG IN TEM\nNếu lệnh đã gửi, kiểm tra WMS/máy in; không tự in lại.");
}
fn brush(rgb:u32)->HBRUSH{BRUSHES.with(|b|*b.borrow_mut().entry(rgb).or_insert_with(||unsafe{CreateSolidBrush(color(rgb))}))}
fn background()->HBRUSH{BG.with(|b|{if b.get().0.is_null(){b.set(unsafe{CreateSolidBrush(color(COLOR_BG))});}b.get()})}
pub fn initialize()->Result<()>{
    unsafe{
        let controls=INITCOMMONCONTROLSEX{dwSize:std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,dwICC:ICC_LISTVIEW_CLASSES|ICC_DATE_CLASSES|ICC_STANDARD_CLASSES};
        if !InitCommonControlsEx(&controls).as_bool(){return Err("Không khởi tạo được điều khiển Windows.".into());}
        let instance=instance()?;
        let icon=LoadIconW(Some(instance),PCWSTR(1usize as *const u16)).or_else(|_|LoadIconW(None,IDI_APPLICATION)).map_err(failure)?;
        for (name,proc) in [(MAIN_CLASS,main_proc as unsafe extern "system" fn(HWND,u32,WPARAM,LPARAM)->LRESULT),(MODAL_CLASS,modal_proc)]{
            let name=wide(name);
            let wc=WNDCLASSW{style:CS_HREDRAW|CS_VREDRAW,lpfnWndProc:Some(proc),hInstance:instance,hIcon:icon,
                hCursor:LoadCursorW(None,IDC_ARROW).map_err(failure)?,hbrBackground:background(),lpszClassName:PCWSTR(name.as_ptr()),..Default::default()};
            if RegisterClassW(&wc)==0{return Err("Không đăng ký được cửa sổ Windows.".into());}
        }
    }Ok(())
}
pub fn main_window(title:&str)->Result<HWND>{
    let c=wide(MAIN_CLASS);let t=wide(title);
    unsafe{CreateWindowExW(WINDOW_EX_STYLE(0),PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN|WS_CLIPSIBLINGS,
        CW_USEDEFAULT,CW_USEDEFAULT,1380,850,None,None,Some(instance()?),None).map_err(failure)}
}
pub fn window_size(hwnd:HWND)->(i32,i32){let mut r=RECT::default();unsafe{let _=GetClientRect(hwnd,&mut r);}(r.right.max(0),r.bottom.max(0))}
pub fn scale(hwnd:HWND,n:i32)->i32{let dpi=unsafe{GetDpiForWindow(hwnd)}.max(96);((n as i64*dpi as i64+48)/96) as i32}
// Native single-line EDIT does not expose a vertical-alignment style.
// Keep a real EDIT (including password, selection and scanner behavior) inside a centered sibling frame.
fn edit_frame(hwnd:HWND)->Option<HWND>{EDIT_FRAMES.with(|m|m.borrow().get(&(hwnd.0 as usize)).copied())}
fn edit_line_height(hwnd:HWND)->i32{
    unsafe{
        let dc=GetDC(Some(hwnd));if dc.0.is_null(){return scale(hwnd,22);}
        let f=send(hwnd,WM_GETFONT,0,0);
        let old=SelectObject(dc,HGDIOBJ(f as *mut c_void));
        let mut tm=TEXTMETRICW::default();
        let height=if GetTextMetricsW(dc,&mut tm).as_bool(){tm.tmHeight+scale(hwnd,2)}else{scale(hwnd,22)};
        if !old.0.is_null(){let _=SelectObject(dc,old);}let _=ReleaseDC(Some(hwnd),dc);height
    }
}
pub fn set_rect(hwnd:HWND,x:i32,y:i32,w:i32,h:i32){
    unsafe{
        if let Some(frame)=edit_frame(hwnd){
            let _=MoveWindow(frame,x,y,w.max(1),h.max(1),true);
            let side=scale(hwnd,8);let line=edit_line_height(hwnd).min(h.max(1));
            let _=SetWindowPos(hwnd,Some(HWND_TOP),x+side,y+(h-line)/2,(w-2*side).max(1),line,SWP_NOACTIVATE);
        }else{let _=MoveWindow(hwnd,x,y,w.max(1),h.max(1),true);}
    }
}
pub fn edit_is_centered(hwnd:HWND)->bool{
    let Some(frame)=edit_frame(hwnd)else{return false;};
    let(mut a,mut b)=(RECT::default(),RECT::default());
    unsafe{let _=GetWindowRect(frame,&mut a);let _=GetWindowRect(hwnd,&mut b);}
    (a.top+a.bottom-b.top-b.bottom).abs()<=2&&b.top>=a.top&&b.bottom<=a.bottom
}
pub fn visible(hwnd:HWND)->bool{unsafe{IsWindowVisible(hwnd).as_bool()}}
pub fn show(hwnd:HWND,on:bool){unsafe{if let Some(frame)=edit_frame(hwnd){let _=ShowWindow(frame,if on{SW_SHOW}else{SW_HIDE});}let _=ShowWindow(hwnd,if on{SW_SHOW}else{SW_HIDE});}}
pub fn enable(hwnd:HWND,on:bool){unsafe{if let Some(frame)=edit_frame(hwnd){let _=EnableWindow(frame,on);invalidate(frame);}let _=EnableWindow(hwnd,on);}}
pub fn focus(hwnd:HWND){unsafe{let _=SetFocus(Some(hwnd));}}
pub fn invalidate(hwnd:HWND){unsafe{let _=InvalidateRect(Some(hwnd),None,true);}}
pub fn set_text(hwnd:HWND,text:&str){let w=wide(text);unsafe{let _=SetWindowTextW(hwnd,PCWSTR(w.as_ptr()));}invalidate(hwnd);}
pub fn get_text(hwnd:HWND)->String{unsafe{let n=GetWindowTextLengthW(hwnd).max(0) as usize;let mut w=vec![0;n+1];let got=GetWindowTextW(hwnd,&mut w).max(0) as usize;String::from_utf16_lossy(&w[..got])}}
pub fn send(hwnd:HWND,msg:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(hwnd,msg,Some(WPARAM(w)),Some(LPARAM(l))).0}}
fn font_handle(dpi:u32,pt:i32,bold:bool)->HFONT{
    FONTS.with(|cache|{
        let mut cache=cache.borrow_mut();*cache.entry((dpi,pt,bold)).or_insert_with(||{
            let face=wide("Segoe UI");
            unsafe{CreateFontW(-((pt as i64*dpi as i64+36)/72) as i32,0,0,0,if bold{700}else{400},0,0,0,
              DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,
              DEFAULT_PITCH.0 as u32|FF_DONTCARE.0 as u32,PCWSTR(face.as_ptr()))}
        })
    })
}
pub fn font(hwnd:HWND,pt:i32,bold:bool){let f=font_handle(unsafe{GetDpiForWindow(hwnd)}.max(96),pt,bold);send(hwnd,WM_SETFONT,f.0 as usize,1);}
pub fn child(parent:HWND,class:&str,text:&str,id:u16,style:WINDOW_STYLE,ex:WINDOW_EX_STYLE,pt:i32,bold:bool)->Result<HWND>{
    let c=wide(class);let t=wide(text);
    let hwnd=unsafe{CreateWindowExW(ex,PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_CHILD|style,0,0,1,1,Some(parent),Some(HMENU(id as usize as *mut c_void)),Some(instance()?),None).map_err(failure)?};
    font(hwnd,pt,bold);Ok(hwnd)
}
pub fn label(parent:HWND,text:&str,id:u16,pt:i32,bold:bool,center:bool)->Result<HWND>{
    child(parent,"STATIC",text,id,WINDOW_STYLE(0x000d|if center{0x0200}else{0}),WINDOW_EX_STYLE(0),pt,bold)
}
pub fn button(parent:HWND,text:&str,id:u16)->Result<HWND>{
    child(parent,"BUTTON",text,id,WS_TABSTOP|WINDOW_STYLE(BS_OWNERDRAW as u32),WINDOW_EX_STYLE(0),10,true)
}
pub fn checkbox(parent:HWND,text:&str,id:u16)->Result<HWND>{
    child(parent,"BUTTON",text,id,WS_TABSTOP|WINDOW_STYLE(BS_AUTOCHECKBOX as u32),WINDOW_EX_STYLE(0),11,true)
}
pub fn checked(hwnd:HWND)->bool{send(hwnd,BM_GETCHECK,0,0)==BST_CHECKED.0 as isize}
pub fn set_checked(hwnd:HWND,yes:bool){send(hwnd,BM_SETCHECK,if yes{BST_CHECKED.0 as usize}else{BST_UNCHECKED.0 as usize},0);}
pub fn edit(parent:HWND,text:&str,id:u16,pt:i32,extra:u32,max:usize)->Result<HWND>{
    let multi=extra & ES_MULTILINE as u32 != 0;
    let frame=if multi{None}else{Some(child(parent,"STATIC","",id+2000,WS_CLIPSIBLINGS|WINDOW_STYLE(0x0100),WS_EX_CLIENTEDGE,pt,false)?)};
    let h=child(parent,"EDIT",text,id,WS_TABSTOP|WINDOW_STYLE(if multi{extra}else{ES_AUTOHSCROLL as u32|extra}),if multi{WS_EX_CLIENTEDGE}else{WINDOW_EX_STYLE(0)},pt,pt>16)?;
    if let Some(frame)=frame{EDIT_FRAMES.with(|m|{m.borrow_mut().insert(h.0 as usize,frame);});}
    if max>0{send(h,EM_SETLIMITTEXT,max,0);}Ok(h)
}
pub fn browser_parent(parent:HWND,id:u16)->Result<HWND>{child(parent,"STATIC","",id,WS_CLIPCHILDREN|WS_CLIPSIBLINGS,WINDOW_EX_STYLE(0),10,false)}
pub fn listbox(parent:HWND,id:u16)->Result<HWND>{child(parent,"LISTBOX","",id,WS_TABSTOP|WS_VSCROLL|WINDOW_STYLE(LBS_NOTIFY as u32|LBS_NOINTEGRALHEIGHT as u32),WS_EX_CLIENTEDGE,11,false)}
pub fn list_add(hwnd:HWND,s:&str){let w=wide(s);send(hwnd,LB_ADDSTRING,0,w.as_ptr() as isize);}
pub fn list_select(hwnd:HWND,i:usize){send(hwnd,LB_SETCURSEL,i,0);}
pub fn list_selected(hwnd:HWND)->Option<usize>{let n=send(hwnd,LB_GETCURSEL,0,0);if n<0{None}else{Some(n as usize)}}
pub fn combo(parent:HWND,id:u16,items:&[&str])->Result<HWND>{
    let h=child(parent,"COMBOBOX","",id,WS_TABSTOP|WS_VSCROLL|WINDOW_STYLE(CBS_DROPDOWNLIST as u32),WINDOW_EX_STYLE(0),11,false)?;
    for item in items{let w=wide(item);send(h,CB_ADDSTRING,0,w.as_ptr() as isize);}send(h,CB_SETCURSEL,0,0);Ok(h)
}
pub fn combo_selected(hwnd:HWND)->usize{send(hwnd,CB_GETCURSEL,0,0).max(0) as usize}
pub fn date(parent:HWND,id:u16)->Result<HWND>{
    let h=child(parent,"SysDateTimePick32","",id,WS_TABSTOP|WINDOW_STYLE(DTS_SHORTDATEFORMAT),WINDOW_EX_STYLE(0),11,false)?;
    let format=wide("dd/MM/yyyy");send(h,DTM_SETFORMATW,0,format.as_ptr() as isize);set_date(h,Local::now().date_naive());Ok(h)
}
pub fn get_date(h:HWND)->Result<NaiveDate>{
    let mut time=SYSTEMTIME::default();let r=send(h,DTM_GETSYSTEMTIME,0,&mut time as *mut _ as isize);
    if r!=GDT_VALID.0 as isize{return Err("Ngày không hợp lệ.".into());}
    NaiveDate::from_ymd_opt(time.wYear as i32,time.wMonth as u32,time.wDay as u32).ok_or_else(||"Ngày không hợp lệ.".into())
}
pub fn set_date(h:HWND,d:NaiveDate){let t=SYSTEMTIME{wYear:d.year() as u16,wMonth:d.month() as u16,wDay:d.day() as u16,..Default::default()};send(h,DTM_SETSYSTEMTIME,GDT_VALID.0 as usize,&t as *const _ as isize);}
pub fn grid(parent:HWND,id:u16,headers:&[(&str,i32)])->Result<HWND>{
    let h=child(parent,"SysListView32","",id,WS_TABSTOP|WS_HSCROLL|WS_VSCROLL|WINDOW_STYLE(LVS_REPORT as u32|LVS_SINGLESEL as u32|LVS_SHOWSELALWAYS as u32),WS_EX_CLIENTEDGE,10,false)?;
    send(h,LVM_SETEXTENDEDLISTVIEWSTYLE,0,(LVS_EX_FULLROWSELECT|LVS_EX_GRIDLINES) as isize);
    for (i,(name,width)) in headers.iter().enumerate(){
        let mut s=wide(name);
        let c=LVCOLUMNW{mask:LVCF_TEXT|LVCF_WIDTH,cx:scale(parent,*width),pszText:PWSTR(s.as_mut_ptr()),..Default::default()};
        if send(h,LVM_INSERTCOLUMNW,i,&c as *const _ as isize)<0{return Err("Không tạo được cột bảng.".into());}
    }Ok(h)
}
pub fn grid_widths(h:HWND,widths:&[i32]){for (i,w) in widths.iter().enumerate(){send(h,LVM_SETCOLUMNWIDTH,i,(*w).max(24) as isize);}}
pub fn grid_rows(h:HWND,rows:&[Vec<String>]){
    send(h,WM_SETREDRAW,0,0);send(h,LVM_DELETEALLITEMS,0,0);
    for (i,row) in rows.iter().enumerate(){
        if row.is_empty(){continue;}
        let mut text=wide(&row[0]);let mut item=LVITEMW{mask:LVIF_TEXT,iItem:i as i32,iSubItem:0,pszText:PWSTR(text.as_mut_ptr()),..Default::default()};
        if send(h,LVM_INSERTITEMW,0,&item as *const _ as isize)<0{continue;}
        for (j,value) in row.iter().enumerate().skip(1){let mut text=wide(value);item.iSubItem=j as i32;item.pszText=PWSTR(text.as_mut_ptr());send(h,LVM_SETITEMTEXTW,i,&item as *const _ as isize);}
    }send(h,WM_SETREDRAW,1,0);invalidate(h);
}
pub fn grid_selected(h:HWND)->Option<usize>{let i=send(h,LVM_GETNEXTITEM,usize::MAX,LVNI_SELECTED as isize);if i<0{None}else{Some(i as usize)}}
pub fn info(owner:HWND,title:&str,text:&str){message(owner,title,text,MB_OK|MB_ICONINFORMATION);}
pub fn warn(owner:HWND,title:&str,text:&str){message(owner,title,text,MB_OK|MB_ICONWARNING);}
pub fn ask(owner:HWND,title:&str,text:&str)->bool{message(owner,title,text,MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)==IDYES}
fn message(owner:HWND,title:&str,text:&str,flags:MESSAGEBOX_STYLE)->MESSAGEBOX_RESULT{
    let t=wide(title);let v=wide(text);unsafe{MessageBoxW(Some(owner),PCWSTR(v.as_ptr()),PCWSTR(t.as_ptr()),flags)}
}
pub fn warning_grid(hwnd:HWND){
    // Hide the system header; the app paints a matching pink header separately.
    unsafe{let style=GetWindowLongW(hwnd,GWL_STYLE);SetWindowLongW(hwnd,GWL_STYLE,style|0x4000);let ex=GetWindowLongW(hwnd,GWL_EXSTYLE);SetWindowLongW(hwnd,GWL_EXSTYLE,ex & !0x0200);let _=SetWindowPos(hwnd,None,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE|SWP_FRAMECHANGED);}
    send(hwnd,LVM_SETEXTENDEDLISTVIEWSTYLE,0,0);
    send(hwnd,LVM_SETBKCOLOR,0,color(0xfee2e2).0 as isize);
    send(hwnd,LVM_SETTEXTBKCOLOR,0,color(0xfee2e2).0 as isize);
    send(hwnd,LVM_SETTEXTCOLOR,0,color(0x991b1b).0 as isize);
    font(hwnd,13,false);
}
pub fn save_file(owner:HWND,title:&str,name:&str)->Option<PathBuf>{
    let filter=wide("Excel Workbook (*.xlsx)\0*.xlsx\0");let extension=wide("xlsx");let title=wide(title);
    let mut filename=vec![0u16;32768];let n=wide(name);filename[..n.len()].copy_from_slice(&n);
    let mut of=OPENFILENAMEW{lStructSize:std::mem::size_of::<OPENFILENAMEW>() as u32,hwndOwner:owner,lpstrFilter:PCWSTR(filter.as_ptr()),lpstrFile:PWSTR(filename.as_mut_ptr()),nMaxFile:filename.len() as u32,lpstrTitle:PCWSTR(title.as_ptr()),lpstrDefExt:PCWSTR(extension.as_ptr()),Flags:OFN_OVERWRITEPROMPT|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR,..Default::default()};
    if !unsafe{GetSaveFileNameW(&mut of)}.as_bool(){return None;}
    let end=filename.iter().position(|n|*n==0).unwrap_or(filename.len());
    Some(PathBuf::from(String::from_utf16_lossy(&filename[..end])))
}
fn label_colors(id:u16,text:&str)->(u32,u32){
    match id{
        910|913=>(0x064e3b,0xd1fae5),
        911|912=>(0xffffff,0xb91c1c),
        915|916..=921=>(0x991b1b,0xfee2e2),
        914=>(0x78350f,0xfef3c7),
        1060=>(0xffffff,COLOR_BLUE),
        1035|1045 if text.starts_with("Đã")||text.starts_with("Máy đã")=>(0x064e3b,0xd1fae5),
        1003 if text.starts_with("CẢNH BÁO")||text.starts_with("LỖI")=>(0xffffff,0xb91c1c),
        1003 if text.starts_with("ĐANG")||text.starts_with("THIẾT LẬP")||text.starts_with("1 SKU · 1 KIỆN")=>(0x1e40af,0xe7f0ff),
        1003 if text.starts_with("ĐÃ DỪNG")||text.starts_with("ĐÃ THOÁT")=>(0x92400e,0xfef3c7),
        1003 if text.starts_with("SẴN SÀNG")||text.starts_with("SUPRA SẴN SÀNG")||text.starts_with("HOÀN TẤT")=>(0x176039,0xe1f3e8),
        1003=>(COLOR_GRAY,0xe7edf5),
        190=>(COLOR_GRAY,COLOR_BG),
        _=>(COLOR_NAVY,COLOR_BG)
    }
}
fn draw_label(d:&DRAWITEMSTRUCT,id:u16){
    let text=get_text(d.hwndItem);let (fg,bg)=label_colors(id,&text);
    unsafe{
        FillRect(d.hDC,&d.rcItem,brush(bg));
        SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,color(fg));
        let f=send(d.hwndItem,WM_GETFONT,0,0);let prev=SelectObject(d.hDC,HGDIOBJ(f as *mut c_void));
        let style=GetWindowLongW(d.hwndItem,GWL_STYLE);
        let align=if id==190{DT_RIGHT}else if style&0x0200!=0{DT_CENTER}else{DT_LEFT};
        let mut rect=d.rcItem;let pad=scale(d.hwndItem,if matches!(id,1003|1060){10}else{2});rect.left+=pad;rect.right-=pad;
        let mut buf=wide(&text);
        if !text.contains('\n')&&!matches!(id,1003|1011..=1016|1021|1033|1041|1043|1046|1062|931|914){
            DrawTextW(d.hDC,&mut buf,&mut rect,align|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX);
        }else{
            let mut measured=rect;DrawTextW(d.hDC,&mut buf,&mut measured,DT_CALCRECT|DT_WORDBREAK|DT_NOPREFIX);
            let height=(measured.bottom-measured.top).max(0);rect.top+=(rect.bottom-rect.top-height).max(0)/2;
            DrawTextW(d.hDC,&mut buf,&mut rect,align|DT_WORDBREAK|DT_NOPREFIX);
        }
        if !prev.0.is_null(){let _=SelectObject(d.hDC,prev);}
    }
}
fn common_proc(_hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->Option<LRESULT>{
    match msg{
        WM_COMMAND if (2000..3000).contains(&((w.0&0xffff) as u16)) && ((w.0>>16)&0xffff)==0=>{
            let edit=EDIT_FRAMES.with(|m|m.borrow().iter().find(|(_,frame)|frame.0 as isize==l.0).map(|(h,_)|HWND(*h as *mut c_void)));
            if let Some(edit)=edit{if unsafe{IsWindowEnabled(edit)}.as_bool(){focus(edit);}return Some(LRESULT(0));}
            None
        }
        WM_NOTIFY if l.0!=0=>{
            let header=unsafe{&*(l.0 as *const NMHDR)};
            if header.idFrom!=932||header.code!=NM_CUSTOMDRAW{return None;}
            let cd=unsafe{&mut *(l.0 as *mut NMLVCUSTOMDRAW)};
            match cd.nmcd.dwDrawStage.0{
                1=>Some(LRESULT(0x20)),
                0x00010001=>Some(LRESULT(0x20)),
                0x00030001=>{
                    if cd.iSubItem==0{
                        cd.clrText=color(0xffffff);cd.clrTextBk=color(0xb91c1c);
                        let f=font_handle(unsafe{GetDpiForWindow(header.hwndFrom)}.max(96),13,true);
                        unsafe{let _=SelectObject(cd.nmcd.hdc,HGDIOBJ(f.0));}
                        Some(LRESULT(2))
                    }else{
                        cd.clrText=color(0x991b1b);cd.clrTextBk=color(0xfee2e2);
                        let f=font_handle(unsafe{GetDpiForWindow(header.hwndFrom)}.max(96),13,false);
                        unsafe{let _=SelectObject(cd.nmcd.hdc,HGDIOBJ(f.0));}
                        Some(LRESULT(2))
                    }
                }
                _=>Some(LRESULT(0))
            }
        }
        WM_DRAWITEM=>{
            if l.0==0{return Some(LRESULT(0));}
            let d=unsafe{&*(l.0 as *const DRAWITEMSTRUCT)};
            let id=d.CtlID as u16;
            if id==190||id>=1000||(910..999).contains(&id){draw_label(d,id);return Some(LRESULT(1));}
            let disabled=(d.itemState.0&ODS_DISABLED.0)!=0;
            let nav=(NAV_BASE..NAV_BASE+7).contains(&id);
            let chosen=ACTIVE_NAV.with(|x|x.get()==id);
            let ready_badge=id==202&&disabled&&get_text(d.hwndItem)=="SUPRA ĐÃ SẴN SÀNG";
            let base=if ready_badge{COLOR_GREEN}else if disabled{0xd8dce2}else if nav{if chosen{COLOR_NAVY}else{0xe7edf5}}else{match id{202|205|224|322|OK=>COLOR_GREEN,STOP|WEB_STOP|241|303=>COLOR_RED,BACK=>0xc4761c,EXIT=>COLOR_GRAY,_=>COLOR_BLUE}};
            let text_color=if ready_badge{0xffffff}else if disabled{0x6e7681}else if nav&&!chosen{0x1e2d44}else{0xffffff};
            let base=if !disabled&&(d.itemState.0&ODS_SELECTED.0)!=0{COLOR_NAVY}else{base};
            unsafe{
                let brush=CreateSolidBrush(color(base));FillRect(d.hDC,&d.rcItem,brush);let _=DeleteObject(HGDIOBJ(brush.0));
                SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,color(text_color));
                let mut text=wide(&get_text(d.hwndItem));let mut rect=d.rcItem;
                rect.left+=4;rect.right-=4;
                DrawTextW(d.hDC,&mut text,&mut rect,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX);
                if (d.itemState.0&ODS_FOCUS.0)!=0{let mut f=d.rcItem;f.left+=3;f.top+=3;f.right-=3;f.bottom-=3;let _=DrawFocusRect(d.hDC,&f);}
            }Some(LRESULT(1))
        }
        WM_CTLCOLORSTATIC=>{
            let dc=HDC(w.0 as *mut c_void);
            let id=unsafe{GetDlgCtrlID(HWND(l.0 as *mut c_void))};
            let hwnd=HWND(l.0 as *mut c_void);
            let (fg,bg)=if (2000..3000).contains(&id)||edit_frame(hwnd).is_some(){(COLOR_NAVY,if unsafe{IsWindowEnabled(hwnd)}.as_bool(){0xffffff}else{0xe7edf5})}else{label_colors(id as u16,&get_text(hwnd))};
            unsafe{SetTextColor(dc,color(fg));SetBkColor(dc,color(bg));SetBkMode(dc,OPAQUE);}
            Some(LRESULT(brush(bg).0 as isize))
        }
        _=>None
    }
}
unsafe extern "system" fn main_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if let Some(r)=common_proc(hwnd,msg,w,l){return r;}
    match msg{
        WM_COMMAND=>{
            let id=(w.0&0xffff) as u16;let code=(w.0>>16)&0xffff;
            if code==0{
                if BUSY.with(|b|b.get()){
                    if id==STOP||id==WEB_STOP{request_stop(hwnd);}else{dispatch_aux(id);}
                }else{enqueue(Event::Command(id));}
            }LRESULT(0)
        }
        WM_NOTIFY=>{
            if l.0!=0{
                let n=unsafe{&*(l.0 as *const NMHDR)};
                if n.idFrom==SKU_GRID as usize&&n.code==NM_DBLCLK{if BUSY.with(|b|b.get()){dispatch_aux(302);}else{enqueue(Event::Command(302));}}
                if n.idFrom==HISTORY_DATE as usize&&n.code==DTN_DATETIMECHANGE{if BUSY.with(|b|b.get()){dispatch_aux(HISTORY_DATE);}else{enqueue(Event::Command(HISTORY_DATE));}}
            }LRESULT(0)
        }
        WM_SIZE=>{enqueue(Event::Resize);LRESULT(0)}
        WM_DPICHANGED=>{
            if l.0!=0{let r=unsafe{&*(l.0 as *const RECT)};unsafe{let _=SetWindowPos(hwnd,None,r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);}}
            enqueue(Event::Resize);LRESULT(0)
        }
        WM_GETMINMAXINFO=>{
            if l.0!=0{let p=unsafe{&mut *(l.0 as *mut MINMAXINFO)};p.ptMinTrackSize.x=scale(hwnd,1040);p.ptMinTrackSize.y=scale(hwnd,675);}LRESULT(0)
        }
        WM_TIMER=>{if w.0==99{close_toast(hwnd);}else{enqueue(Event::Tick(w.0));}LRESULT(0)}
        WM_APP=>{enqueue(Event::Tick(3));LRESULT(0)}
        WM_CLOSE=>{
            if BUSY.with(|b|b.get()){warn(hwnd,"Đang xử lý","Đang thực hiện nghiệp vụ. Không được đóng ứng dụng giữa thao tác.");}
            else{enqueue(Event::Close);}LRESULT(0)
        }
        WM_DESTROY=>{close_toast(hwnd);unsafe{PostQuitMessage(0);}LRESULT(0)}
        _=>unsafe{DefWindowProcW(hwnd,msg,w,l)}
    }
}
unsafe extern "system" fn modal_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if let Some(r)=common_proc(hwnd,msg,w,l){return r;}
    match msg{
        WM_COMMAND=>{
            let id=(w.0&0xffff) as u16;let code=(w.0>>16)&0xffff;
            if (code==0&&[OK,BACK,EXIT].contains(&id))||(id==MODAL_LIST&&code==LBN_DBLCLK as usize){MODAL_RESULT.with(|r|r.set(if id==MODAL_LIST{OK as i32}else{id as i32}));}LRESULT(0)
        }
        WM_CLOSE=>{MODAL_RESULT.with(|r|r.set(903));LRESULT(0)}
        _=>unsafe{DefWindowProcW(hwnd,msg,w,l)}
    }
}
pub struct Modal{pub hwnd:HWND,owner:HWND,children:Vec<HWND>}
impl Modal{
    pub fn new(owner:HWND,title:&str,w:i32,h:i32)->Result<Self>{
        let c=wide(MODAL_CLASS);let t=wide(title);let w=scale(owner,w);let h=scale(owner,h);
        let mut rect=RECT::default();unsafe{let _=GetWindowRect(owner,&mut rect);}
        let hwnd=unsafe{CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_CONTROLPARENT,PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_CAPTION|WS_SYSMENU|WS_POPUP|WS_CLIPCHILDREN,
            rect.left+(rect.right-rect.left-w)/2,rect.top+(rect.bottom-rect.top-h)/2,w,h,Some(owner),None,Some(instance()?),None).map_err(failure)?};
        enable(owner,false);Ok(Self{hwnd,owner,children:vec![]})
    }
    pub fn place(&mut self,h:HWND,x:i32,y:i32,w:i32,height:i32)->HWND{
        self.children.push(h);set_rect(h,scale(self.hwnd,x),scale(self.hwnd,y),scale(self.hwnd,w),scale(self.hwnd,height));show(h,true);h
    }
    pub fn label(&mut self,text:&str,id:u16,pt:i32,bold:bool,center:bool,x:i32,y:i32,w:i32,h:i32)->Result<HWND>{let c=label(self.hwnd,text,id,pt,bold,center)?;Ok(self.place(c,x,y,w,h))}
    pub fn button(&mut self,text:&str,id:u16,x:i32,y:i32,w:i32,h:i32)->Result<HWND>{let c=button(self.hwnd,text,id)?;Ok(self.place(c,x,y,w,h))}
    pub fn wait(&self,default:u16,multiline:Option<HWND>,focus_on:Option<HWND>)->u16{self.wait_cancel(default,EXIT,multiline,focus_on)}
    pub fn wait_cancel(&self,default:u16,cancel_id:u16,multiline:Option<HWND>,focus_on:Option<HWND>)->u16{
        MODAL_RESULT.with(|r|r.set(-1));show(self.hwnd,true);
        if let Some(h)=focus_on{focus(h);}
        let mut msg=MSG::default();
        loop{
            let r=MODAL_RESULT.with(|r|r.get());if r>=0{return if r==903{cancel_id}else{r as u16};}
            let got=unsafe{GetMessageW(&mut msg,None,0,0)}.0;
            if got<=0{if got==0{unsafe{PostQuitMessage(msg.wParam.0 as i32);}}return EXIT;}
            if msg.message==WM_KEYDOWN{
                if msg.wParam.0==VK_ESCAPE.0 as usize{return cancel_id;}
                if msg.wParam.0==VK_RETURN.0 as usize&&multiline!=Some(unsafe{GetFocus()}){let id=unsafe{GetDlgCtrlID(GetFocus())} as u16;return if [OK,BACK,EXIT].contains(&id){id}else{default};}
            }
            unsafe{if !IsDialogMessageW(self.hwnd,&msg).as_bool(){let _=TranslateMessage(&msg);DispatchMessageW(&msg);}}
        }
    }
}
impl Drop for Modal{fn drop(&mut self){EDIT_FRAMES.with(|m|{let mut m=m.borrow_mut();for h in &self.children{m.remove(&(h.0 as usize));}});unsafe{let _=DestroyWindow(self.hwnd);}enable(self.owner,true);unsafe{let _=SetForegroundWindow(self.owner);}}}
