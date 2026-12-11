//! Native Win32 widgets and dialogs; no HTML UI runtime.
use std::{cell::{Cell,RefCell},collections::{HashMap,VecDeque},ffi::c_void,path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering}}};
use chrono::{Datelike,NaiveDate,Local};
use windows::{core::{PCWSTR,PWSTR},Win32::{
    Foundation::{HWND,HINSTANCE,WPARAM,LPARAM,LRESULT,RECT,POINT,COLORREF,SYSTEMTIME},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{WindowsAndMessaging::*,Shell::{Shell_NotifyIconW,NOTIFYICONDATAW,NIF_MESSAGE,NIF_ICON,NIF_TIP,NIM_ADD,NIM_DELETE},Controls::*,Controls::Dialogs::*,HiDpi::GetDpiForWindow,Input::KeyboardAndMouse::{EnableWindow,IsWindowEnabled,SetFocus,GetFocus,VK_RETURN,VK_ESCAPE}}
}};
pub type Result<T>=std::result::Result<T,String>;
pub const MAIN_CLASS:&str="SupraEvenAgentMainV2";
const MODAL_CLASS:&str="SupraEvenAgentDialogV2";
pub const NAV_BASE:u16=100;pub const STOP:u16=203;pub const WEB_STOP:u16=225;
pub const OK:u16=900;pub const BACK:u16=901;pub const EXIT:u16=902;pub const MODAL_LIST:u16=905;
pub const SO:u16=200;pub const SKU_GRID:u16=310;pub const HISTORY_DATE:u16=320;
const TRAY_MESSAGE:u32=WM_APP+20;
const RESTORE_MESSAGE:u32=WM_APP+21;
const TRAY_OPEN:u16=740;const TRAY_EXIT:u16=741;const TRAY_FALLBACK_EXIT:usize=0x1fe0;
pub const CORRECTION_OTHER:u16=936;pub const CORRECTION_REASON:u16=935;
pub const COLOR_NAVY:u32=0x1a2b45;pub const COLOR_BG:u32=0xf7f9fc;pub const COLOR_BLUE:u32=0x1e66af;
#[link(name="uxtheme")]extern "system"{fn SetWindowTheme(hwnd:HWND,app:*const u16,id:*const u16)->i32;}
#[link(name="dwmapi")]extern "system"{fn DwmSetWindowAttribute(hwnd:HWND,attribute:u32,value:*const i32,size:u32)->i32;}
// Documented common-control subclass API, no undocumented dark-mode ordinals.
#[link(name="comctl32")]extern "system"{
    #[link_name="SetWindowSubclass"]fn install_subclass(hwnd:HWND,proc:unsafe extern "system" fn(HWND,u32,WPARAM,LPARAM,usize,usize)->LRESULT,id:usize,data:usize)->i32;
    #[link_name="DefSubclassProc"]fn next_subclass(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT;
    #[link_name="RemoveWindowSubclass"]fn remove_subclass(hwnd:HWND,proc:unsafe extern "system" fn(HWND,u32,WPARAM,LPARAM,usize,usize)->LRESULT,id:usize)->i32;
}
const GRID_BG:u32=0x182331;const GRID_ALT:u32=0x1b2735;const GRID_HEADER:u32=0x233140;
const GRID_TEXT:u32=0xc8d3df;const GRID_HEADER_TEXT:u32=0xd6e0eb;const GRID_LINE:u32=0x304050;const GRID_SELECTION:u32=0x294865;
pub const COLOR_GREEN:u32=0x17844b;pub const COLOR_RED:u32=0xb13131;pub const COLOR_GRAY:u32=0x646e78;pub const COLOR_AMBER:u32=0xa65b09;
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
    static ACTIVE_INFO:Cell<u16>=const{Cell::new(330)};
    static TRAY_ACTIVE:Cell<bool>=const{Cell::new(false)};
    static TASKBAR_CREATED:Cell<u32>=const{Cell::new(0)};
    static FALLBACK_MENU:Cell<bool>=const{Cell::new(false)};
    static FONTS:RefCell<HashMap<(u32,i32,bool,bool),HFONT>>=RefCell::new(HashMap::new());
    static AUX:RefCell<Option<Box<dyn FnMut(u16)>>>=RefCell::new(None);
    static TOAST:Cell<HWND>=const{Cell::new(HWND(std::ptr::null_mut()))};
    static BRUSHES:RefCell<HashMap<u32,HBRUSH>>=RefCell::new(HashMap::new());
    static DARK:Cell<bool>=const{Cell::new(false)};
    static THEME_MODE:Cell<u16>=const{Cell::new(245)};
    static THEME_CHILDREN:RefCell<HashMap<usize,String>>=RefCell::new(HashMap::new());
    static EDIT_FRAMES:RefCell<HashMap<usize,HWND>>=RefCell::new(HashMap::new());
}
fn enqueue(event:Event){EVENTS.with(|q|q.borrow_mut().push_back(event));}
pub fn event()->Option<Event>{EVENTS.with(|q|q.borrow_mut().pop_front())}
pub fn discard_commands(){EVENTS.with(|q|q.borrow_mut().retain(|e|!matches!(e,Event::Command(_))));}
pub fn busy(v:bool,cancel:Option<Arc<AtomicBool>>){BUSY.with(|x|x.set(v));CANCEL.with(|x|*x.borrow_mut()=cancel);}
pub fn active_nav(id:u16){ACTIVE_NAV.with(|x|x.set(id));}
pub fn active_info(id:u16){ACTIVE_INFO.with(|x|x.set(id));}
pub fn auxiliary(handler:Option<Box<dyn FnMut(u16)>>){AUX.with(|a|*a.borrow_mut()=handler);}
fn dispatch_aux(id:u16){
    let handler=AUX.with(|a|a.borrow_mut().take());
    if let Some(mut h)=handler{h(id);AUX.with(|a|*a.borrow_mut()=Some(h));}
}
pub fn toast_active()->bool{TOAST.with(|t|!t.get().0.is_null())}
pub fn dismiss_toast(){
    TOAST.with(|t|{let h=t.replace(HWND::default());if !h.0.is_null(){unsafe{let _=KillTimer(Some(h),99);let _=DestroyWindow(h);}}});
}
fn close_toast(_owner:HWND){dismiss_toast();}
pub fn toast(owner:HWND,message:&str){notice(owner,"Thông báo",message,914);}
fn notice(owner:HWND,title:&str,message:&str,kind:u16){
    dismiss_toast();
    let root=if owner.0.is_null(){owner}else{unsafe{GetAncestor(owner,GA_ROOTOWNER)}};
    let owner=if root.0.is_null(){owner}else{root};
    let c=wide(MODAL_CLASS);let t=wide("");let w=scale(owner,456);let h=scale(owner,150);
    let mut area=RECT::default();
    unsafe{
        let monitor=MonitorFromWindow(owner,MONITOR_DEFAULTTONEAREST);
        let mut mi=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
        if GetMonitorInfoW(monitor,&mut mi).as_bool(){area=mi.rcWork;}
        else{let _=SystemParametersInfoW(SPI_GETWORKAREA,0,Some((&mut area as *mut RECT).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));}
    }
    if area.right<=area.left{return;}
    let Ok(instance)=instance()else{return;};
    let Ok(win)=(unsafe{CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_POPUP|WS_BORDER,
        area.right-w-scale(owner,16),area.bottom-h-scale(owner,16),w,h,if owner.0.is_null(){None}else{Some(owner)},None,Some(instance),None)})else{return;};
    if let Ok(heading)=label(win,title,if kind==922{924}else if kind==923{925}else{926},12,true,false){
        set_rect(heading,scale(owner,10),scale(owner,10),w-scale(owner,20),scale(owner,31));show(heading,true);
    }
    if let Ok(body)=label(win,message,kind,11,false,false){
        set_rect(body,scale(owner,10),scale(owner,43),w-scale(owner,20),h-scale(owner,54));show(body,true);
    }
    TOAST.with(|t|t.set(win));
    unsafe{if SetTimer(Some(win),99,5000,None)==0{dismiss_toast();return;}let _=ShowWindow(win,SW_SHOWNOACTIVATE);}
}
/// Fatal startup errors have no main message loop; keep only a timed toast loop.
pub fn fatal_notice(title:&str,message:&str){
    let _=initialize();
    notice(HWND::default(),title,message,923);
    if !toast_active(){message_box_fallback(title,message);return;}
    let mut msg=MSG::default();
    while toast_active(){let got=unsafe{GetMessageW(&mut msg,None,0,0)}.0;if got<=0{break;}unsafe{let _=TranslateMessage(&msg);DispatchMessageW(&msg);}}
    dismiss_toast();
}
fn message_box_fallback(title:&str,message_text:&str){message(HWND::default(),title,message_text,MB_OK|MB_ICONWARNING);}
pub fn request_stop(owner:HWND){
    CANCEL.with(|c|{if let Some(c)=c.borrow().as_ref(){c.store(true,Ordering::Release);}});
    toast(owner,"ĐÃ YÊU CẦU DỪNG IN TEM\nNếu lệnh đã gửi, kiểm tra WMS/máy in; không tự in lại.");
}
fn brush(rgb:u32)->HBRUSH{BRUSHES.with(|b|*b.borrow_mut().entry(rgb).or_insert_with(||unsafe{CreateSolidBrush(color(rgb))}))}
pub fn dark()->bool{DARK.with(|d|d.get())}
pub fn theme_mode()->u16{THEME_MODE.with(|d|d.get())}
fn background()->HBRUSH{brush(if dark(){0x151c28}else{COLOR_BG})}
fn field_palette(on:bool)->(u32,u32){if dark(){if on{(0xe7edf5,0x202b3c)}else{(0x8291a5,0x263140)}}else if on{(COLOR_NAVY,0xffffff)}else{(0x6e7681,0xe7edf5)}}
fn title_theme(hwnd:HWND){let v=if dark(){1i32}else{0};unsafe{let _=DwmSetWindowAttribute(hwnd,20,&v,4);}}
fn normal_grid(hwnd:HWND)->bool{matches!(unsafe{GetDlgCtrlID(hwnd)},310|323|937|938)}
fn paint_grid_header(hwnd:HWND,dc:HDC){
    let mut area=RECT::default();unsafe{let _=GetClientRect(hwnd,&mut area);FillRect(dc,&area,brush(GRID_HEADER));SetBkMode(dc,TRANSPARENT);SetTextColor(dc,color(GRID_HEADER_TEXT));}
    let f=font_handle(unsafe{GetDpiForWindow(hwnd)}.max(96),11,true);
    let prev=unsafe{SelectObject(dc,HGDIOBJ(f.0))};
    let count=send(hwnd,HDM_GETITEMCOUNT,0,0).max(0) as usize;
    for i in 0..count{
        let mut rect=RECT::default();if send(hwnd,HDM_GETITEMRECT,i,&mut rect as *mut _ as isize)==0{continue;}
        let mut buf=[0u16;256];
        let mut item=HDITEMW{mask:HDI_TEXT,pszText:PWSTR(buf.as_mut_ptr()),cchTextMax:buf.len() as i32,..Default::default()};
        if send(hwnd,HDM_GETITEMW,i,&mut item as *mut _ as isize)==0{continue;}
        let sep=RECT{left:rect.right-1,top:rect.top,right:rect.right,bottom:rect.bottom};
        unsafe{FillRect(dc,&sep,brush(GRID_LINE));}
        rect.left+=scale(hwnd,7);rect.right-=scale(hwnd,5);
        let len=buf.iter().position(|&c|c==0).unwrap_or(buf.len());
        unsafe{DrawTextW(dc,&mut buf[..len],&mut rect,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);}
    }
    let bottom=RECT{left:area.left,top:area.bottom-1,right:area.right,bottom:area.bottom};
    unsafe{FillRect(dc,&bottom,brush(GRID_LINE));if !prev.0.is_null(){let _=SelectObject(dc,prev);}}
}
unsafe extern "system" fn header_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM,id:usize,_:usize)->LRESULT{
    if msg==WM_NCDESTROY{let _=remove_subclass(hwnd,header_proc,id);return next_subclass(hwnd,msg,w,l);}
    if dark(){
        match msg{
            WM_ERASEBKGND=>return LRESULT(1),
            WM_PAINT=>{let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(hwnd,&mut ps);paint_grid_header(hwnd,dc);let _=EndPaint(hwnd,&ps);return LRESULT(0);}
            WM_PRINTCLIENT=>{paint_grid_header(hwnd,HDC(w.0 as *mut c_void));return LRESULT(0);}
            _=>{}
        }
    }
    next_subclass(hwnd,msg,w,l)
}
fn date_calendar_palette(hwnd:HWND){
    // Calendar palette uses documented MCM/DTM colors; Windows may retain
    // system chrome for its interactive dropdown on some OS versions.
    let (fg,bg,head)=if dark(){(GRID_TEXT,GRID_BG,GRID_HEADER)}else{(COLOR_NAVY,0xffffff,0xe7edf5)};
    for (part,rgb) in [(0,bg),(1,fg),(2,head),(3,fg),(4,bg),(5,0x8291a5)]{send(hwnd,DTM_SETMCCOLOR,part,color(rgb).0 as isize);}
}
fn paint_date(hwnd:HWND,dc:HDC){
    let mut r=RECT::default();unsafe{let _=GetClientRect(hwnd,&mut r);FillRect(dc,&r,brush(GRID_BG));FrameRect(dc,&r,brush(GRID_LINE));}
    let button=RECT{left:r.right-scale(hwnd,28),top:r.top+1,right:r.right-1,bottom:r.bottom-1};
    unsafe{FillRect(dc,&button,brush(GRID_HEADER));SetBkMode(dc,TRANSPARENT);SetTextColor(dc,color(GRID_TEXT));}
    let prev=unsafe{SelectObject(dc,HGDIOBJ(font_handle(GetDpiForWindow(hwnd).max(96),11,false).0))};
    let mut txt=wide(&get_date(hwnd).map(|d|d.format("%d/%m/%Y").to_string()).unwrap_or_default());
    r.left+=scale(hwnd,7);r.right=button.left;
    let mut br=button;let mut arrow=wide("▾");
    unsafe{DrawTextW(dc,&mut txt,&mut r,DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);DrawTextW(dc,&mut arrow,&mut br,DT_SINGLELINE|DT_CENTER|DT_VCENTER|DT_NOPREFIX);if !prev.0.is_null(){let _=SelectObject(dc,prev);}}
}
unsafe extern "system" fn date_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM,id:usize,_:usize)->LRESULT{
    if msg==WM_NCDESTROY{let _=remove_subclass(hwnd,date_proc,id);return next_subclass(hwnd,msg,w,l);}
    // Keep the native segmented date editor during keyboard focus.
    if dark()&&GetFocus()!=hwnd{
        match msg{
            WM_ERASEBKGND=>return LRESULT(1),
            WM_PAINT=>{let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(hwnd,&mut ps);paint_date(hwnd,dc);let _=EndPaint(hwnd,&ps);return LRESULT(0);}
            WM_PRINTCLIENT=>{paint_date(hwnd,HDC(w.0 as *mut c_void));return LRESULT(0);}
            _=>{}
        }
    }
    let result=next_subclass(hwnd,msg,w,l);
    if matches!(msg,WM_SETFOCUS|WM_KILLFOCUS|DTM_SETSYSTEMTIME){invalidate(hwnd);}
    result
}
fn apply_child_theme(hwnd:HWND,class:&str){
    let name=wide(if dark(){"DarkMode_Explorer"}else{"Explorer"});
    unsafe{let _=SetWindowTheme(hwnd,name.as_ptr(),std::ptr::null());}
    if class=="SysListView32"{
        let (fg,bg)=if dark()&&normal_grid(hwnd){(GRID_TEXT,GRID_BG)}else if unsafe{GetDlgCtrlID(hwnd)}==932{if dark(){(0xffc5c5,0x3b242b)}else{(0x991b1b,0xfee2e2)}}else{field_palette(true)};
        if normal_grid(hwnd){send(hwnd,LVM_SETEXTENDEDLISTVIEWSTYLE,LVS_EX_GRIDLINES as usize,if dark(){0}else{LVS_EX_GRIDLINES as isize});}
        send(hwnd,LVM_SETBKCOLOR,0,color(bg).0 as isize);
        send(hwnd,LVM_SETTEXTBKCOLOR,0,color(bg).0 as isize);
        send(hwnd,LVM_SETTEXTCOLOR,0,color(fg).0 as isize);
        let header=HWND(send(hwnd,LVM_GETHEADER,0,0) as *mut c_void);
        if !header.0.is_null(){unsafe{let _=SetWindowTheme(header,name.as_ptr(),std::ptr::null());if normal_grid(hwnd){let _=install_subclass(header,header_proc,1,0);}}grid_header_font(hwnd);invalidate(header);}
    }
    if class=="SysDateTimePick32"{date_calendar_palette(hwnd);unsafe{let _=install_subclass(hwnd,date_proc,2,0);}}
    invalidate(hwnd);
}
pub fn set_theme(hwnd:HWND,mode:u16,hour:u32){
    THEME_MODE.with(|m|m.set(mode));
    let next=mode==247||(mode==245&&(hour<6||hour>=18));
    DARK.with(|d|d.set(next));
    title_theme(hwnd);
    THEME_CHILDREN.with(|c|{let mut c=c.borrow_mut();c.retain(|id,class|{let h=HWND(*id as *mut c_void);if !unsafe{IsWindow(Some(h))}.as_bool(){return false;}apply_child_theme(h,class);true});});
    unsafe{let _=RedrawWindow(Some(hwnd),None,None,RDW_INVALIDATE|RDW_ERASE|RDW_ALLCHILDREN|RDW_UPDATENOW);}
}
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
fn tray_data(hwnd:HWND)->NOTIFYICONDATAW{
    NOTIFYICONDATAW{cbSize:std::mem::size_of::<NOTIFYICONDATAW>() as u32,hWnd:hwnd,uID:1,..Default::default()}
}
fn tray_fallback(hwnd:HWND,on:bool){
    if FALLBACK_MENU.with(|v|v.get())==on{return;}
    unsafe{
        let menu=GetSystemMenu(hwnd,false);
        if menu.0.is_null(){return;}
        if on{let t=wide("Thoát (khay không khả dụng)");if AppendMenuW(menu,MF_STRING,TRAY_FALLBACK_EXIT,PCWSTR(t.as_ptr())).is_ok(){FALLBACK_MENU.with(|v|v.set(true));}}
        else{let _=DeleteMenu(menu,TRAY_FALLBACK_EXIT as u32,MF_BYCOMMAND);FALLBACK_MENU.with(|v|v.set(false));}
    }
}
pub fn tray_install(hwnd:HWND)->bool{
    if TRAY_ACTIVE.with(|v|v.get()){return true;}
    let registered=wide("TaskbarCreated");
    TASKBAR_CREATED.with(|v|v.set(unsafe{RegisterWindowMessageW(PCWSTR(registered.as_ptr()))}));
    let mut data=tray_data(hwnd);
    let icon=instance().ok().and_then(|i|unsafe{LoadIconW(Some(i),PCWSTR(1usize as *const u16)).ok()});
    let Some(icon)=icon else{tray_fallback(hwnd,true);return false;};
    data.uFlags=NIF_MESSAGE|NIF_ICON|NIF_TIP;data.uCallbackMessage=TRAY_MESSAGE;data.hIcon=icon;
    let title=wide("Hỗ trợ nghiệp vụ hàng chẵn");
    let len=title.len().min(data.szTip.len());data.szTip[..len].copy_from_slice(&title[..len]);
    let ok=unsafe{Shell_NotifyIconW(NIM_ADD,&data)}.as_bool();
    TRAY_ACTIVE.with(|v|v.set(ok));tray_fallback(hwnd,!ok);ok
}
pub fn tray_remove(hwnd:HWND){
    if TRAY_ACTIVE.with(|v|v.replace(false)){let data=tray_data(hwnd);unsafe{let _=Shell_NotifyIconW(NIM_DELETE,&data);}}
}
pub fn restore_running()->bool{
    let class=wide(MAIN_CLASS);
    unsafe{
        if let Ok(hwnd)=FindWindowW(PCWSTR(class.as_ptr()),PCWSTR::null()){
            let mut pid=0u32;
            GetWindowThreadProcessId(hwnd,Some(&mut pid));
            if pid!=0{let _=AllowSetForegroundWindow(pid);}
            return PostMessageW(Some(hwnd),RESTORE_MESSAGE,WPARAM(0),LPARAM(0)).is_ok();
        }
    }false
}
pub fn tray_restore(hwnd:HWND){
    unsafe{
        let _=ShowWindow(hwnd,if IsIconic(hwnd).as_bool(){SW_RESTORE}else{SW_SHOW});
        if IsWindowEnabled(hwnd).as_bool(){let _=SetForegroundWindow(hwnd);}
        else{let popup=GetLastActivePopup(hwnd);if popup!=hwnd&&!popup.0.is_null(){let _=ShowWindow(popup,SW_SHOW);let _=SetForegroundWindow(popup);}}
    }
}
fn tray_hide(hwnd:HWND){
    if tray_install(hwnd){unsafe{let _=ShowWindow(hwnd,SW_HIDE);}}
    else{unsafe{let _=ShowWindow(hwnd,SW_MINIMIZE);}warn(hwnd,"Khay hệ thống","Không tạo được icon khay. Dùng menu hệ thống trên thanh tác vụ để mở hoặc chọn Thoát.");}
}
fn tray_exit(hwnd:HWND){
    if BUSY.with(|v|v.get())||!unsafe{IsWindowEnabled(hwnd)}.as_bool(){
        tray_restore(hwnd);warn(hwnd,"Đang xử lý","Hoàn tất hoặc dừng nghiệp vụ an toàn trước khi thoát ứng dụng.");return;
    }
    enqueue(Event::Close);
}
fn tray_menu(hwnd:HWND){
    unsafe{
        let Ok(menu)=CreatePopupMenu()else{return;};
        let open=wide("Mở phần mềm");let exit=wide("Thoát");
        let _=AppendMenuW(menu,MF_STRING,TRAY_OPEN as usize,PCWSTR(open.as_ptr()));
        let _=AppendMenuW(menu,MF_SEPARATOR,0,PCWSTR::null());
        let _=AppendMenuW(menu,MF_STRING,TRAY_EXIT as usize,PCWSTR(exit.as_ptr()));
        let mut p=POINT::default();
        if GetCursorPos(&mut p).is_ok(){
            let _=SetForegroundWindow(hwnd);
            let command=TrackPopupMenu(menu,TPM_RIGHTBUTTON|TPM_RETURNCMD,p.x,p.y,Some(0),hwnd,None).0 as u16;
            match command{TRAY_OPEN=>tray_restore(hwnd),TRAY_EXIT=>tray_exit(hwnd),_=>{}}
        }
        let _=DestroyMenu(menu);
        let _=PostMessageW(Some(hwnd),WM_NULL,WPARAM(0),LPARAM(0));
    }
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
// Avoid moving unchanged controls: MoveWindow(TRUE) invalidates the parent
// and can cause a flash even when only the selected tab has changed.
fn at_rect(hwnd:HWND,x:i32,y:i32,w:i32,h:i32)->bool{
    unsafe{
        let Ok(parent)=GetParent(hwnd)else{return false;};
        let mut origin=POINT{x,y};let mut rect=RECT::default();
        if !ClientToScreen(parent,&mut origin).as_bool()||GetWindowRect(hwnd,&mut rect).is_err(){return false;}
        rect.left==origin.x&&rect.top==origin.y&&rect.right-rect.left==w.max(1)&&rect.bottom-rect.top==h.max(1)
    }
}
pub fn set_rect(hwnd:HWND,x:i32,y:i32,w:i32,h:i32){
    unsafe{
        if let Some(frame)=edit_frame(hwnd){
            if !at_rect(frame,x,y,w,h){let _=MoveWindow(frame,x,y,w.max(1),h.max(1),true);}
            let side=scale(hwnd,8);let line=edit_line_height(hwnd).min(h.max(1));
            if !at_rect(hwnd,x+side,y+(h-line)/2,w-2*side,line){let _=SetWindowPos(hwnd,Some(HWND_TOP),x+side,y+(h-line)/2,(w-2*side).max(1),line,SWP_NOACTIVATE);}
        }else if !at_rect(hwnd,x,y,w,h){let _=MoveWindow(hwnd,x,y,w.max(1),h.max(1),true);}
    }
}
pub fn edit_is_centered(hwnd:HWND)->bool{
    let Some(frame)=edit_frame(hwnd)else{return false;};
    let(mut a,mut b)=(RECT::default(),RECT::default());
    unsafe{let _=GetWindowRect(frame,&mut a);let _=GetWindowRect(hwnd,&mut b);}
    (a.top+a.bottom-b.top-b.bottom).abs()<=2&&b.top>=a.top&&b.bottom<=a.bottom
}
pub fn visible(hwnd:HWND)->bool{unsafe{IsWindowVisible(hwnd).as_bool()}}
pub fn show(hwnd:HWND,on:bool){
    unsafe{
        let apply=|h:HWND|{if (GetWindowLongW(h,GWL_STYLE) as u32&WS_VISIBLE.0!=0)!=on{let _=ShowWindow(h,if on{SW_SHOW}else{SW_HIDE});}};
        if let Some(frame)=edit_frame(hwnd){apply(frame);}apply(hwnd);
    }
}
pub fn enable(hwnd:HWND,on:bool){unsafe{if let Some(frame)=edit_frame(hwnd){if IsWindowEnabled(frame).as_bool()!=on{let _=EnableWindow(frame,on);invalidate(frame);}}if IsWindowEnabled(hwnd).as_bool()!=on{let _=EnableWindow(hwnd,on);}}}
pub fn focus(hwnd:HWND){unsafe{let _=SetFocus(Some(hwnd));}}
pub fn invalidate(hwnd:HWND){unsafe{let _=InvalidateRect(Some(hwnd),None,true);}}
pub fn set_text(hwnd:HWND,text:&str){if get_text(hwnd)==text{return;}let w=wide(text);unsafe{let _=SetWindowTextW(hwnd,PCWSTR(w.as_ptr()));}invalidate(hwnd);}
pub fn document_start(hwnd:HWND){send(hwnd,EM_SETSEL,0,0);send(hwnd,EM_SCROLLCARET,0,0);}
pub fn get_text(hwnd:HWND)->String{unsafe{let n=GetWindowTextLengthW(hwnd).max(0) as usize;let mut w=vec![0;n+1];let got=GetWindowTextW(hwnd,&mut w).max(0) as usize;String::from_utf16_lossy(&w[..got])}}
pub fn send(hwnd:HWND,msg:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(hwnd,msg,Some(WPARAM(w)),Some(LPARAM(l))).0}}
fn font_handle(dpi:u32,pt:i32,bold:bool)->HFONT{font_face(dpi,pt,bold,false)}
fn font_face(dpi:u32,pt:i32,bold:bool,icon:bool)->HFONT{
    FONTS.with(|cache|{
        let mut cache=cache.borrow_mut();*cache.entry((dpi,pt,bold,icon)).or_insert_with(||{
            let face=wide(if icon{"Segoe MDL2 Assets"}else{"Segoe UI"});
            unsafe{CreateFontW(-((pt as i64*dpi as i64+36)/72) as i32,0,0,0,if bold{700}else{400},0,0,0,
              DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,
              DEFAULT_PITCH.0 as u32|FF_DONTCARE.0 as u32,PCWSTR(face.as_ptr()))}
        })
    })
}
pub fn font(hwnd:HWND,pt:i32,bold:bool){let f=font_handle(unsafe{GetDpiForWindow(hwnd)}.max(96),pt,bold);if send(hwnd,WM_GETFONT,0,0)!=f.0 as isize{send(hwnd,WM_SETFONT,f.0 as usize,1);}}
pub fn child(parent:HWND,class:&str,text:&str,id:u16,style:WINDOW_STYLE,ex:WINDOW_EX_STYLE,pt:i32,bold:bool)->Result<HWND>{
    let c=wide(class);let t=wide(text);
    let hwnd=unsafe{CreateWindowExW(ex,PCWSTR(c.as_ptr()),PCWSTR(t.as_ptr()),WS_CHILD|style,0,0,1,1,Some(parent),Some(HMENU(id as usize as *mut c_void)),Some(instance()?),None).map_err(failure)?};
    font(hwnd,pt,bold);THEME_CHILDREN.with(|c|{c.borrow_mut().insert(hwnd.0 as usize,class.into());});apply_child_theme(hwnd,class);Ok(hwnd)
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
    send(h,LVM_SETEXTENDEDLISTVIEWSTYLE,0,(LVS_EX_FULLROWSELECT|LVS_EX_GRIDLINES|LVS_EX_DOUBLEBUFFER) as isize);
    for (i,(name,width)) in headers.iter().enumerate(){
        let mut s=wide(name);
        let c=LVCOLUMNW{mask:LVCF_TEXT|LVCF_WIDTH,cx:scale(parent,*width),pszText:PWSTR(s.as_mut_ptr()),..Default::default()};
        if send(h,LVM_INSERTCOLUMNW,i,&c as *const _ as isize)<0{return Err("Không tạo được cột bảng.".into());}
    }apply_child_theme(h,"SysListView32");grid_header_font(h);Ok(h)
}
pub fn grid_header_font(h:HWND){let header=HWND(send(h,LVM_GETHEADER,0,0) as *mut c_void);if !header.0.is_null(){font(header,11,true);}}
pub fn grid_widths(h:HWND,widths:&[i32]){for (i,w) in widths.iter().enumerate(){let width=(*w).max(24) as isize;if send(h,LVM_GETCOLUMNWIDTH,i,0)!=width{send(h,LVM_SETCOLUMNWIDTH,i,width);}}}
pub fn grid_rows(h:HWND,rows:&[Vec<String>]){
    send(h,WM_SETREDRAW,0,0);send(h,LVM_DELETEALLITEMS,0,0);
    for (i,row) in rows.iter().enumerate(){
        if row.is_empty(){continue;}
        let mut text=wide(&row[0]);let mut item=LVITEMW{mask:LVIF_TEXT,iItem:i as i32,iSubItem:0,pszText:PWSTR(text.as_mut_ptr()),..Default::default()};
        if send(h,LVM_INSERTITEMW,0,&item as *const _ as isize)<0{continue;}
        for (j,value) in row.iter().enumerate().skip(1){let mut text=wide(value);item.iSubItem=j as i32;item.pszText=PWSTR(text.as_mut_ptr());send(h,LVM_SETITEMTEXTW,i,&item as *const _ as isize);}
    }send(h,WM_SETREDRAW,1,0);invalidate(h);
}
pub fn grid_count(h:HWND)->usize{send(h,LVM_GETITEMCOUNT,0,0).max(0) as usize}
pub fn grid_checkboxes(h:HWND){send(h,LVM_SETEXTENDEDLISTVIEWSTYLE,4,4);apply_child_theme(h,"SysListView32");}
#[cfg(windows)]pub fn grid_palette_matches(h:HWND)->bool{let (fg,bg)=if dark()&&normal_grid(h){(GRID_TEXT,GRID_BG)}else{field_palette(true)};send(h,LVM_GETBKCOLOR,0,0)==color(bg).0 as isize&&send(h,LVM_GETTEXTBKCOLOR,0,0)==color(bg).0 as isize&&send(h,LVM_GETTEXTCOLOR,0,0)==color(fg).0 as isize&&((send(h,LVM_GETEXTENDEDLISTVIEWSTYLE,0,0)&LVS_EX_GRIDLINES as isize)!=0)==!dark()}
pub fn grid_checked(h:HWND)->Vec<usize>{(0..grid_count(h)).filter(|i|send(h,LVM_GETITEMSTATE,*i,0xf000)&0xf000==0x2000).collect()}
pub fn grid_set_checked(h:HWND,i:usize,on:bool){let item=LVITEMW{stateMask:LIST_VIEW_ITEM_STATE_FLAGS(0xf000),state:LIST_VIEW_ITEM_STATE_FLAGS(if on{0x2000}else{0x1000}),..Default::default()};send(h,LVM_SETITEMSTATE,i,&item as *const _ as isize);}
pub fn grid_selected(h:HWND)->Option<usize>{let i=send(h,LVM_GETNEXTITEM,usize::MAX,LVNI_SELECTED as isize);if i<0{None}else{Some(i as usize)}}
pub fn info(owner:HWND,title:&str,text:&str){notice(owner,title,text,922);}
pub fn warn(owner:HWND,title:&str,text:&str){notice(owner,title,text,923);}
pub fn ask(owner:HWND,title:&str,text:&str)->bool{message(owner,title,text,MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)==IDYES}
fn message(owner:HWND,title:&str,text:&str,flags:MESSAGEBOX_STYLE)->MESSAGEBOX_RESULT{
    let t=wide(title);let v=wide(text);unsafe{MessageBoxW(Some(owner),PCWSTR(v.as_ptr()),PCWSTR(t.as_ptr()),flags)}
}
pub fn warning_grid(hwnd:HWND){
    // Hide the system header; the app paints a matching pink header separately.
    unsafe{let style=GetWindowLongW(hwnd,GWL_STYLE);SetWindowLongW(hwnd,GWL_STYLE,style|0x4000);let ex=GetWindowLongW(hwnd,GWL_EXSTYLE);SetWindowLongW(hwnd,GWL_EXSTYLE,ex & !0x0200);let _=SetWindowPos(hwnd,None,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE|SWP_FRAMECHANGED);}
    send(hwnd,LVM_SETEXTENDEDLISTVIEWSTYLE,0,0);
    let (fg,bg)=if dark(){(0xffc5c5,0x3b242b)}else{(0x991b1b,0xfee2e2)};
    send(hwnd,LVM_SETBKCOLOR,0,color(bg).0 as isize);
    send(hwnd,LVM_SETTEXTBKCOLOR,0,color(bg).0 as isize);
    send(hwnd,LVM_SETTEXTCOLOR,0,color(fg).0 as isize);
    font(hwnd,13,false);
}
pub fn pick_folder(owner:HWND)->Option<PathBuf>{
    use windows::Win32::{UI::Shell::{SHBrowseForFolderW,SHGetPathFromIDListW,BROWSEINFOW,BIF_RETURNONLYFSDIRS,BIF_NEWDIALOGSTYLE},System::Com::CoTaskMemFree};
    let title=wide("Chọn thư mục cha trên ổ đĩa cục bộ");
    let mut display=[0u16;260];
    let mut info=BROWSEINFOW{hwndOwner:owner,pszDisplayName:PWSTR(display.as_mut_ptr()),lpszTitle:PCWSTR(title.as_ptr()),ulFlags:BIF_RETURNONLYFSDIRS|BIF_NEWDIALOGSTYLE,..Default::default()};
    unsafe{let pidl=SHBrowseForFolderW(&mut info);if pidl.is_null(){return None;}let mut path=[0u16;260];let ok=SHGetPathFromIDListW(pidl,&mut path).as_bool();CoTaskMemFree(Some(pidl.cast()));if !ok{return None;}let end=path.iter().position(|&x|x==0).unwrap_or(path.len());Some(PathBuf::from(String::from_utf16_lossy(&path[..end])))}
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
    if dark(){
        return match id{
            910|913|922=>(0x9ce9bc,0x18382d),
            911|912=>(0xffffff,0xb91c1c),
            915|916..=921|923=>(0xffc5c5,0x3b242b),
            914=>(0xffdc9c,0x423321),
            924=>(0xffffff,COLOR_GREEN),925=>(0xffffff,COLOR_RED),926=>(0xffffff,COLOR_AMBER),
            1060=>(0xffffff,0x24558a),
            1035|1045 if text.starts_with("Đã")||text.starts_with("Máy đã")=>(0x9ce9bc,0x18382d),
            1003 if text.starts_with("CẢNH BÁO")||text.starts_with("LỖI")=>(0xffffff,0xb91c1c),
            1003 if text.starts_with("ĐANG")||text.starts_with("THIẾT LẬP")=>(0xb8d8ff,0x223953),
            1003 if text.starts_with("ĐÃ DỪNG")||text.starts_with("ĐÃ THOÁT")=>(0xffdc9c,0x423321),
            1003 if text.starts_with("SẴN SÀNG")||text.starts_with("SUPRA SẴN SÀNG")||text.starts_with("HOÀN TẤT")=>(0x9ce9bc,0x18382d),
            1003=>(0xb9c6d6,0x263140),
            190=>(0x9eacc0,0x151c28),
            _=>(0xe7edf5,0x151c28)
        }
    }
    match id{
        910|913=>(0x064e3b,0xd1fae5),
        911|912=>(0xffffff,0xb91c1c),
        915|916..=921=>(0x991b1b,0xfee2e2),
        914=>(0x78350f,0xfef3c7),
        922=>(0x064e3b,0xd1fae5),923=>(0x991b1b,0xfee2e2),
        924=>(0xffffff,COLOR_GREEN),925=>(0xffffff,COLOR_RED),926=>(0xffffff,COLOR_AMBER),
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
        if !text.contains('\n')&&!matches!(id,1003|1011..=1016|1021|1033|1041|1043|1046|1062|931|914|922|923){
            DrawTextW(d.hDC,&mut buf,&mut rect,align|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX);
        }else{
            let mut measured=rect;DrawTextW(d.hDC,&mut buf,&mut measured,DT_CALCRECT|DT_WORDBREAK|DT_NOPREFIX);
            let height=(measured.bottom-measured.top).max(0);rect.top+=(rect.bottom-rect.top-height).max(0)/2;
            DrawTextW(d.hDC,&mut buf,&mut rect,align|DT_WORDBREAK|DT_NOPREFIX);
        }
        if !prev.0.is_null(){let _=SelectObject(d.hDC,prev);}
    }
}
// Single palette and semantic icon mapping for every native action, including dialogs.
fn action_color(id:u16,text:&str)->u32{
    match id{
        202|205|224|272|282|284|OK=>COLOR_GREEN,
        STOP|WEB_STOP|241|273|283|303=>COLOR_RED,
        222|302=>COLOR_AMBER,
        226 if text.starts_with("MỞ")=>COLOR_AMBER,
        BACK if text.contains("SỬA")=>COLOR_AMBER,
        BACK|EXIT|275=>COLOR_GRAY,
        _=>COLOR_BLUE
    }
}
fn action_icon(id:u16,text:&str)->Option<char>{
    let code=match id{
        100=>0xe8a5,101=>0xe774,102=>0xe713,104=>0xe7ba,106=>0xe946,
        330=>0xe8d4,331=>0xe72e,332=>0xe8b7,333=>0xe774,334=>0xe946,
        201|220=>if text.contains("ẨN"){0xed1a}else{0xe8a7},
        202|205|224|OK=>0xe73e,203|225=>0xe71a,226=>if text.starts_with("MỞ"){0xe785}else{0xe72e},
        204|322=>0xe896,221=>0xe749,222|302=>0xe70f,223=>0xe8a9,
        241|273|283|303=>0xe74d,272|282=>0xe74e,274=>0xe72e,275=>0xe8ac,
        284=>0xe72e,301=>0xe710,321|248|950=>0xe8b7,
        BACK=>if text.contains("SỬA"){0xe70f}else{0xe72b},EXIT=>0xe711,
        _=>return None
    };char::from_u32(code)
}
fn shade(rgb:u32)->u32{((rgb&0xff0000)*4/5&0xff0000)|((rgb&0x00ff00)*4/5&0x00ff00)|((rgb&0xff)*4/5)}
fn common_proc(_hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->Option<LRESULT>{
    match msg{
        WM_COMMAND if (2000..3000).contains(&((w.0&0xffff) as u16)) && ((w.0>>16)&0xffff)==0=>{
            let edit=EDIT_FRAMES.with(|m|m.borrow().iter().find(|(_,frame)|frame.0 as isize==l.0).map(|(h,_)|HWND(*h as *mut c_void)));
            if let Some(edit)=edit{if unsafe{IsWindowEnabled(edit)}.as_bool(){focus(edit);}return Some(LRESULT(0));}
            None
        }
        WM_NOTIFY if l.0!=0=>{
            let header=unsafe{&*(l.0 as *const NMHDR)};
            if header.code!=NM_CUSTOMDRAW{return None;}
            if dark()&&normal_grid(header.hwndFrom){
                let cd=unsafe{&mut *(l.0 as *mut NMLVCUSTOMDRAW)};
                return match cd.nmcd.dwDrawStage.0{
                    1=>Some(LRESULT(0x20)),
                    0x00010001=>{
                        let selected=send(header.hwndFrom,LVM_GETITEMSTATE,cd.nmcd.dwItemSpec,LVIS_SELECTED.0 as isize)&LVIS_SELECTED.0 as isize!=0;
                        cd.clrText=color(if selected{0xe5edf7}else{GRID_TEXT});
                        cd.clrTextBk=color(if selected{GRID_SELECTION}else if cd.nmcd.dwItemSpec%2==0{GRID_BG}else{GRID_ALT});
                        Some(LRESULT(2))
                    }
                    _=>Some(LRESULT(0))
                };
            }
            if header.idFrom!=932{return None;}
            let cd=unsafe{&mut *(l.0 as *mut NMLVCUSTOMDRAW)};
            match cd.nmcd.dwDrawStage.0{
                1=>Some(LRESULT(0x20)),
                0x00010001=>Some(LRESULT(0x20)),
                0x00030001=>{
                    if cd.iSubItem==0||cd.iSubItem==1{
                        cd.clrText=color(0xffffff);cd.clrTextBk=color(0xb91c1c);
                        let f=font_handle(unsafe{GetDpiForWindow(header.hwndFrom)}.max(96),13,true);
                        unsafe{let _=SelectObject(cd.nmcd.hdc,HGDIOBJ(f.0));}
                        Some(LRESULT(2))
                    }else{
                        cd.clrText=color(if dark(){0xffc5c5}else{0x991b1b});cd.clrTextBk=color(if dark(){0x3b242b}else{0xfee2e2});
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
            let main_nav=(NAV_BASE..NAV_BASE+7).contains(&id);
            let info_nav=(330..335).contains(&id);let theme_nav=(245..=247).contains(&id);let nav=main_nav||info_nav||theme_nav;
            let chosen=if theme_nav{theme_mode()==id}else if info_nav{ACTIVE_INFO.with(|x|x.get()==id)}else{ACTIVE_NAV.with(|x|x.get()==id)};
            let ready_badge=id==202&&disabled&&get_text(d.hwndItem)=="SUPRA ĐÃ SẴN SÀNG";
            let caption=get_text(d.hwndItem);
            let base=if ready_badge{COLOR_GREEN}else if disabled{if dark(){0x263140}else{0xd8dce2}}else if nav{if chosen{if dark(){0x24558a}else{COLOR_NAVY}}else if dark(){0x202b3c}else{0xe7edf5}}else{action_color(id,&caption)};
            let text_color=if ready_badge{0xffffff}else if disabled{if dark(){0x8291a5}else{0x6e7681}}else if nav&&!chosen{if dark(){0xe7edf5}else{0x1e2d44}}else{0xffffff};
            let base=if !disabled&&(d.itemState.0&ODS_SELECTED.0)!=0{shade(base)}else{base};
            unsafe{
                let brush=CreateSolidBrush(color(base));FillRect(d.hDC,&d.rcItem,brush);let _=DeleteObject(HGDIOBJ(brush.0));
                SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,color(text_color));
                let dpi=GetDpiForWindow(d.hwndItem).max(96);
                let f=font_handle(dpi,if main_nav{if id==106{10}else{12}}else if info_nav{11}else{10},true);let previous=SelectObject(d.hDC,HGDIOBJ(f.0));
                let mut text=wide(&caption);let mut rect=d.rcItem;
                let pad=scale(d.hwndItem,5);rect.left+=pad;rect.right-=pad;
                if let Some(glyph)=action_icon(id,&caption){
                    let icon_w=scale(d.hwndItem,20);let gap=scale(d.hwndItem,5);
                    let mut measure=RECT::default();DrawTextW(d.hDC,&mut text,&mut measure,DT_CALCRECT|DT_SINGLELINE|DT_NOPREFIX);
                    let avail=(rect.right-rect.left).max(0);
                    let text_w=(measure.right-measure.left).min((avail-icon_w-gap).max(0));
                    let x=rect.left+(avail-icon_w-gap-text_w).max(0)/2;
                    let mut ir=RECT{left:x,right:x+icon_w,top:rect.top,bottom:rect.bottom};
                    let icon_font=font_face(dpi,12,false,true);let _=SelectObject(d.hDC,HGDIOBJ(icon_font.0));
                    let mut icon=wide(&glyph.to_string());DrawTextW(d.hDC,&mut icon,&mut ir,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_NOPREFIX);
                    let _=SelectObject(d.hDC,HGDIOBJ(f.0));rect.left=x+icon_w+gap;rect.right=(rect.left+text_w+1).min(rect.right);
                }
                DrawTextW(d.hDC,&mut text,&mut rect,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX);
                if !previous.0.is_null(){let _=SelectObject(d.hDC,previous);}
                if (d.itemState.0&ODS_FOCUS.0)!=0{let mut f=d.rcItem;f.left+=3;f.top+=3;f.right-=3;f.bottom-=3;let _=DrawFocusRect(d.hDC,&f);}
            }Some(LRESULT(1))
        }
        WM_ERASEBKGND=>{
            let mut rect=RECT::default();unsafe{let _=GetClientRect(_hwnd,&mut rect);FillRect(HDC(w.0 as *mut c_void),&rect,background());}Some(LRESULT(1))
        }
        WM_CTLCOLORSTATIC|WM_CTLCOLOREDIT|WM_CTLCOLORLISTBOX|WM_CTLCOLORBTN=>{
            let dc=HDC(w.0 as *mut c_void);
            let id=unsafe{GetDlgCtrlID(HWND(l.0 as *mut c_void))};
            let hwnd=HWND(l.0 as *mut c_void);
            let (fg,bg)=if (2000..3000).contains(&id)||edit_frame(hwnd).is_some()||matches!(msg,WM_CTLCOLOREDIT|WM_CTLCOLORLISTBOX)||id==335{field_palette(unsafe{IsWindowEnabled(hwnd)}.as_bool())}else{label_colors(id as u16,&get_text(hwnd))};
            unsafe{SetTextColor(dc,color(fg));SetBkColor(dc,color(bg));SetBkMode(dc,OPAQUE);}
            Some(LRESULT(brush(bg).0 as isize))
        }
        _=>None
    }
}
unsafe extern "system" fn main_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if msg!=0&&TASKBAR_CREATED.with(|v|v.get()==msg){TRAY_ACTIVE.with(|v|v.set(false));if !tray_install(hwnd)&&!visible(hwnd){let _=ShowWindow(hwnd,SW_MINIMIZE);}return LRESULT(0);}
    if let Some(r)=common_proc(hwnd,msg,w,l){return r;}
    match msg{
        RESTORE_MESSAGE=>{tray_restore(hwnd);LRESULT(0)}
        TRAY_MESSAGE=>{match l.0 as u32{WM_LBUTTONUP|WM_LBUTTONDBLCLK=>tray_restore(hwnd),WM_RBUTTONUP|WM_CONTEXTMENU=>tray_menu(hwnd),_=>{}}LRESULT(0)}
        WM_SYSCOMMAND if w.0&0xfff0==TRAY_FALLBACK_EXIT&&!TRAY_ACTIVE.with(|v|v.get())=>{tray_exit(hwnd);LRESULT(0)}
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
        WM_SIZE=>{if BUSY.with(|b|b.get()){dispatch_aux(0);}else{enqueue(Event::Resize);}LRESULT(0)}
        WM_DPICHANGED=>{
            if l.0!=0{let r=unsafe{&*(l.0 as *const RECT)};unsafe{let _=SetWindowPos(hwnd,None,r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);}}
            enqueue(Event::Resize);LRESULT(0)
        }
        WM_GETMINMAXINFO=>{
            if l.0!=0{let p=unsafe{&mut *(l.0 as *mut MINMAXINFO)};p.ptMinTrackSize.x=scale(hwnd,1040);p.ptMinTrackSize.y=scale(hwnd,675);}LRESULT(0)
        }
        WM_TIMER=>{if w.0==99{close_toast(hwnd);}else{enqueue(Event::Tick(w.0));}LRESULT(0)}
        WM_APP=>{enqueue(Event::Tick(3));LRESULT(0)}
        WM_CLOSE=>{tray_hide(hwnd);LRESULT(0)}
        WM_DESTROY=>{tray_remove(hwnd);close_toast(hwnd);unsafe{PostQuitMessage(0);}LRESULT(0)}
        _=>unsafe{DefWindowProcW(hwnd,msg,w,l)}
    }
}
unsafe extern "system" fn modal_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if let Some(r)=common_proc(hwnd,msg,w,l){return r;}
    match msg{
        WM_COMMAND=>{
            let id=(w.0&0xffff) as u16;let code=(w.0>>16)&0xffff;
            if id==CORRECTION_OTHER&&code==0{
                if let (Ok(check),Ok(reason))=(unsafe{GetDlgItem(Some(hwnd),CORRECTION_OTHER as i32)},unsafe{GetDlgItem(Some(hwnd),CORRECTION_REASON as i32)}){let on=checked(check);enable(reason,on);show(reason,on);}
                return LRESULT(0);
            }
            if (code==0&&[OK,BACK,EXIT,950,951,952,953,954].contains(&id))||(id==MODAL_LIST&&code==LBN_DBLCLK as usize){MODAL_RESULT.with(|r|r.set(if id==MODAL_LIST{OK as i32}else{id as i32}));}LRESULT(0)
        }
        WM_TIMER if w.0==99&&TOAST.with(|t|t.get()==hwnd)=>{dismiss_toast();LRESULT(0)}
        WM_CLOSE if TOAST.with(|t|t.get()==hwnd)=>{dismiss_toast();LRESULT(0)}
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
        title_theme(hwnd);enable(owner,false);Ok(Self{hwnd,owner,children:vec![]})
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
                if msg.wParam.0==VK_RETURN.0 as usize&&multiline!=Some(unsafe{GetFocus()}){let id=unsafe{GetDlgCtrlID(GetFocus())} as u16;return if [OK,BACK,EXIT,950,951,952,953,954].contains(&id){id}else{default};}
            }
            unsafe{if !IsDialogMessageW(self.hwnd,&msg).as_bool(){let _=TranslateMessage(&msg);DispatchMessageW(&msg);}}
        }
    }
}
impl Drop for Modal{fn drop(&mut self){EDIT_FRAMES.with(|m|{let mut m=m.borrow_mut();for h in &self.children{m.remove(&(h.0 as usize));}});unsafe{let _=DestroyWindow(self.hwnd);}enable(self.owner,true);unsafe{let _=SetForegroundWindow(self.owner);}}}
