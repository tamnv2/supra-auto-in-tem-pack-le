//! Native application binding. Even operation only. No recorder, logs or online updater.
use crate::{native as n,browser::{self,Page},engine::{self,Views,Confirmation,Decision,CorrectionDecision,ReviewMarker},printer,store::{self,WatchItem,BusinessStore},session::{Sessions,Slot,Account},gather::{Gather,Profile},excel,workflow,PRODUCT_NAME,CREDIT};
use chrono::{Local,NaiveDate,SecondsFormat};
use std::{cell::Cell,rc::Rc,collections::HashMap,fs,path::{Path,PathBuf},os::windows::fs::OpenOptionsExt,sync::{Arc,atomic::AtomicBool,mpsc},thread,time::{Instant,Duration}};
use windows::Win32::{Foundation::{HWND,WPARAM,LPARAM},System::Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED},UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::VK_RETURN}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,String>;
fn safe(_:impl std::fmt::Display)->String{"Không đọc hoặc ghi được dữ liệu trên máy. Kiểm tra quyền ghi và dung lượng ổ đĩa.".into()}
fn now()->String{Local::now().to_rfc3339_opts(SecondsFormat::Millis,false)}
const EVEN:u16=0;const WEB:u16=1;const INFO:u16=6;const SETTINGS:u16=2;const ACCOUNT:u16=3;const SKU:u16=4;const HISTORY:u16=5;
const NAV:u16=100;const FOOTER:u16=190;
const SO:u16=200;const SHOW:u16=201;const READY:u16=202;const STOP:u16=203;const EXPORT_CORRECTION:u16=204;const REVIEW:u16=205;
const WEB_HIDE:u16=220;const WEB_PRINT:u16=221;const WEB_CORRECTION:u16=222;const WEB_SKU:u16=223;const WEB_DONE:u16=224;const WEB_STOP:u16=225;
const WEB_PARENTS:[u16;3]=[230,231,232];
const AUTOSTART:u16=240;const CLEAR_BROWSER:u16=241;const IMPORT_PROFILE:u16=260;const PROFILE_STATE:u16=1046;const WEB_BUSY:u16=1047;
const HY_USER:u16=270;const HY_PASS:u16=271;const HY_SAVE:u16=272;const HY_CLEAR:u16=273;const HY_LOGIN:u16=274;const HY_LOGOUT:u16=275;
const CLIENT_USER:u16=280;const CLIENT_PASS:u16=281;const CLIENT_SAVE:u16=282;const CLIENT_CLEAR:u16=283;const ACTIVATE:u16=284;
const SKU_ADD:u16=301;const SKU_EDIT:u16=302;const SKU_DELETE:u16=303;const SKU_GRID:u16=310;const HISTORY_DATE:u16=320;const HISTORY_FOLDER:u16=321;const HISTORY_EXPORT:u16=322;const HISTORY_GRID:u16=323;
const TITLE:u16=1000;const SO_LABEL:u16=1001;const SO_HINT:u16=1002;const STATE:u16=1003;const DETAIL:u16=1004;
const INFO_TITLE:u16=1010;const INFO_PURPOSE:u16=1011;const INFO_PRIVACY:u16=1012;const INFO_RECORDS:u16=1013;const INFO_SESSION:u16=1014;const INFO_SUPPORT:u16=1015;const INFO_NOTE:u16=1016;
const SETTINGS_TITLE:u16=1020;const SETTINGS_NOTE:u16=1021;
const HY_TITLE:u16=1030;const HY_USER_L:u16=1031;const HY_PASS_L:u16=1032;const HY_NOTE:u16=1033;const HY_STATE:u16=1034;const HY_SESSION:u16=1035;
const CLIENT_TITLE:u16=1040;const CLIENT_USER_L:u16=1041;const CLIENT_PASS_L:u16=1042;const CLIENT_NOTE:u16=1043;const CLIENT_STATE:u16=1044;const CLIENT_ACTIVATION:u16=1045;
const SKU_TITLE:u16=1050;const SKU_STATE:u16=1051;const HISTORY_TITLE:u16=1060;const HISTORY_DATE_L:u16=1061;const HISTORY_STATE:u16=1062;
#[derive(Clone)]
struct Widget{h:HWND,page:Option<u16>,pt:i32,bold:bool}
struct App{
    hwnd:HWND,controls:HashMap<u16,Widget>,page:u16,web_visible:bool,web_page:Page,
    root:PathBuf,profile:PathBuf,views:Option<Views>,ready:Option<u64>,busy:bool,
    watch:Vec<WatchItem>,startup:Option<mpsc::Receiver<Result<()>>>,redirects:u8,last_redirect:Instant,
    smoke:bool,aux_state:Option<Rc<Cell<(u16,bool,Page)>>>
}
impl App{
    fn create(root:PathBuf,smoke:bool)->Result<Self>{
        let hwnd=n::main_window(&format!("{PRODUCT_NAME} | 2.0.1"))?;
        let exe=std::env::current_exe().map_err(safe)?;let dir=exe.parent().ok_or_else(||"Không xác định thư mục phần mềm.".to_string())?;
        let profile=if smoke{root.join("gather-profile.json")}else{Profile::discover(&root,dir)};
        let mut a=Self{hwnd,controls:HashMap::new(),page:WEB,web_visible:true,web_page:Page::Print,root,profile,views:None,ready:None,busy:false,watch:vec![],startup:None,redirects:0,last_redirect:Instant::now()-Duration::from_secs(5),smoke,aux_state:None};
        a.compose()?;a.layout();a.refresh_accounts();a.refresh_watch();a.refresh_history();a.controls_state();Ok(a)
    }
    fn insert(&mut self,id:u16,page:Option<u16>,h:HWND,pt:i32,bold:bool){self.controls.insert(id,Widget{h,page,pt,bold});}
    fn h(&self,id:u16)->HWND{self.controls[&id].h}
    fn l(&mut self,p:Option<u16>,id:u16,text:&str,pt:i32,bold:bool,center:bool)->Result<()>{
        let h=n::label(self.hwnd,text,id,pt,bold,center)?;self.insert(id,p,h,pt,bold);Ok(())
    }
    fn b(&mut self,p:Option<u16>,id:u16,text:&str)->Result<()>{let h=n::button(self.hwnd,text,id)?;self.insert(id,p,h,10,true);Ok(())}
    fn e(&mut self,p:u16,id:u16,text:&str,pt:i32,style:u32,max:usize)->Result<()>{let h=n::edit(self.hwnd,text,id,pt,style,max)?;self.insert(id,Some(p),h,pt,pt>16);Ok(())}
    fn compose(&mut self)->Result<()>{
        for (i,label) in ["IN TEM CHẴN","TRÌNH DUYỆT WMS","CÀI ĐẶT","TÀI KHOẢN TẬP KẾT","SKU CẦN KIỂM TRA","LỊCH SỬ IN TEM","THÔNG TIN PHẦN MỀM"].iter().enumerate(){self.b(None,NAV+i as u16,label)?;}
        self.l(None,FOOTER,CREDIT,9,false,true)?;
        self.l(Some(EVEN),TITLE,"IN TEM CHẴN | Nhập SO để mở trực tiếp đơn hàng",18,true,false)?;
        self.l(Some(EVEN),SO_LABEL,"MÃ SO",12,true,false)?;self.e(EVEN,SO,"",23,ES_UPPERCASE as u32,50)?;
        self.l(Some(EVEN),SO_HINT,"Nhấn Enter để in nhãn",10,false,false)?;
        self.l(Some(EVEN),STATE,"CHỜ THIẾT LẬP MÁY IN · Đăng nhập và chọn máy in WMS",12,true,false)?;
        for (id,text) in [(SHOW,"ẨN TRÌNH DUYỆT"),(READY,"SUPRA SẴN SÀNG"),(STOP,"DỪNG IN TEM"),(EXPORT_CORRECTION,"XUẤT BÁO CÁO SỬA KIỆN"),(REVIEW,"ĐÃ KIỂM TRA WMS · MỞ KHÓA")]{self.b(Some(EVEN),id,text)?;}
        self.e(EVEN,DETAIL,"Đăng nhập WMS, kiểm tra máy in rồi bấm SUPRA SẴN SÀNG.",11,ES_READONLY as u32|ES_MULTILINE as u32|ES_AUTOVSCROLL as u32,0)?;
        for (id,text) in [(WEB_PRINT,"WMS · KIỆN HÀNG"),(WEB_CORRECTION,"WMS · SỬA KIỆN"),(WEB_SKU,"WMS · THÔNG TIN CHÍNH"),(WEB_HIDE,"ẨN TRÌNH DUYỆT"),(WEB_DONE,"ĐÃ SỬA XONG · KIỂM TRA LẠI SO"),(WEB_STOP,"DỪNG THIẾT LẬP")]{self.b(Some(WEB),id,text)?;}
        for id in WEB_PARENTS{let h=n::browser_parent(self.hwnd,id)?;self.insert(id,Some(WEB),h,10,false);}
        self.l(Some(INFO),INFO_TITLE,"THÔNG TIN VÀ BẢO MẬT PHẦN MỀM",17,true,false)?;
        let h=n::checkbox(self.hwnd,"Tự chạy khi đăng nhập Windows",AUTOSTART)?;self.insert(AUTOSTART,Some(SETTINGS),h,11,true);
        self.b(Some(SETTINGS),CLEAR_BROWSER,"XÓA DỮ LIỆU TRÌNH DUYỆT")?;
        self.l(Some(SETTINGS),INFO_NOTE,"Xóa dữ liệu trình duyệt sẽ đăng xuất WMS và xóa mật khẩu WebView2 đã lưu. Lịch sử in tem, sửa kiện và tài khoản tập kết độc lập được giữ nguyên.",10,false,false)?;
        self.l(Some(INFO),INFO_PURPOSE,"MỤC ĐÍCH SỬ DỤNG\nHỗ trợ nghiệp vụ hàng chẵn, hoàn toàn phi lợi nhuận, không thu phí. Công cụ độc lập, không phải phần mềm chính thức của nhà cung cấp WMS.",11,false,false)?;
        self.l(Some(INFO),INFO_PRIVACY,"BẢO MẬT VÀ QUYỀN RIÊNG TƯ\nKhông ghi hình, không thu thập nhật ký kỹ thuật, không theo dõi người dùng, không tự gửi dữ liệu về người phát triển.",11,false,false)?;
        self.l(Some(INFO),INFO_RECORDS,"DỮ LIỆU NGHIỆP VỤ\nChỉ lưu lịch sử in tem, sửa kiện, danh sách SKU và cài đặt cần thiết tại máy. Xuất Excel do người dùng chủ động thực hiện.",11,false,false)?;
        self.l(Some(INFO),INFO_SESSION,"KẾT NỐI VÀ TÀI KHOẢN\nWebView2 truy cập WMS và API tập kết HY1 cần mạng. Tài khoản do người dùng cung cấp được mã hóa tại máy; không đọc hoặc xuất mật khẩu trình duyệt.",11,false,false)?;
        self.l(Some(INFO),INFO_SUPPORT,&format!("HỖ TRỢ\nKhông tự cập nhật hoặc gọi dịch vụ cloud riêng. Sử dụng trong phạm vi doanh nghiệp cho phép. Nếu có bất kỳ vấn đề gì, xin liên hệ ngay người phát triển để xử lý.\n{CREDIT}"),11,false,false)?;
        self.l(Some(SETTINGS),SETTINGS_TITLE,"CÀI ĐẶT · IN TEM CHẴN",17,true,false)?;
        self.l(Some(SETTINGS),SETTINGS_NOTE,"Thiết lập máy in trực tiếp trên WMS, sau đó xác nhận SUPRA SẴN SÀNG.",11,false,false)?;
        self.b(Some(ACCOUNT),IMPORT_PROFILE,"NẠP CẤU HÌNH HY1")?;
        self.l(Some(ACCOUNT),PROFILE_STATE,"",10,false,false)?;
        self.l(Some(WEB),WEB_BUSY,"ĐANG THỰC HIỆN NGHIỆP VỤ WMS · Chờ hoàn tất hoặc bấm DỪNG IN TEM để thao tác trực tiếp trình duyệt.",14,true,true)?;
        for (id,text,pt,bold) in [(HY_TITLE,"Kho HY1",16,true),(HY_USER_L,"Tên đăng nhập",10,false),(HY_PASS_L,"Mật khẩu",10,false),(HY_NOTE,"Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",10,false),(HY_STATE,"Chưa lưu tài khoản.",10,false),(HY_SESSION,"Chưa có phiên tập kết HY1",10,true),(CLIENT_TITLE,"Xác thực tập kết",16,true),(CLIENT_USER_L,"Định danh client được cấp",10,false),(CLIENT_PASS_L,"OAuth client secret",10,false),(CLIENT_NOTE,"Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",10,false),(CLIENT_STATE,"Chưa lưu tài khoản.",10,false),(CLIENT_ACTIVATION,"Chưa kích hoạt máy.",10,true)]{self.l(Some(ACCOUNT),id,text,pt,bold,false)?;}
        self.e(ACCOUNT,HY_USER,"",11,0,256)?;self.e(ACCOUNT,HY_PASS,"",11,ES_PASSWORD as u32,512)?;
        self.e(ACCOUNT,CLIENT_USER,"",11,0,256)?;self.e(ACCOUNT,CLIENT_PASS,"",11,ES_PASSWORD as u32,512)?;
        for (id,text) in [(HY_SAVE,"Lưu tài khoản"),(HY_CLEAR,"Xóa tài khoản"),(HY_LOGIN,"Đăng nhập / Kiểm tra"),(HY_LOGOUT,"Đăng xuất"),(CLIENT_SAVE,"Lưu tài khoản"),(CLIENT_CLEAR,"Xóa tài khoản"),(ACTIVATE,"Kích hoạt máy")]{self.b(Some(ACCOUNT),id,text)?;}
        self.l(Some(SKU),SKU_TITLE,"SKU CẦN KIỂM TRA",17,true,false)?;
        for (id,text) in [(SKU_ADD,"THÊM"),(SKU_EDIT,"SỬA"),(SKU_DELETE,"XÓA")]{self.b(Some(SKU),id,text)?;}
        self.l(Some(SKU),SKU_STATE,"Danh sách lưu trên máy này.",10,false,false)?;
        let h=n::grid(self.hwnd,SKU_GRID,&[("STT",70),("SKU",170),("Tên sản phẩm",360),("Thời gian thêm",200),("Sửa lần cuối",200)])?;self.insert(SKU_GRID,Some(SKU),h,10,false);
        self.l(Some(HISTORY),HISTORY_TITLE,"LỊCH SỬ IN TEM",17,true,false)?;
        self.l(Some(HISTORY),HISTORY_DATE_L,"Ngày in",11,false,false)?;
        let h=n::date(self.hwnd,HISTORY_DATE)?;self.insert(HISTORY_DATE,Some(HISTORY),h,11,false);
        self.b(Some(HISTORY),HISTORY_FOLDER,"MỞ THƯ MỤC LƯU TRỮ")?;self.b(Some(HISTORY),HISTORY_EXPORT,"XUẤT EXCEL")?;
        self.l(Some(HISTORY),HISTORY_STATE,"",10,false,false)?;
        let h=n::grid(self.hwnd,HISTORY_GRID,&[("STT",90),("Ngày",200),("Giờ in",190),("SO",350),("Số kiện",170)])?;self.insert(HISTORY_GRID,Some(HISTORY),h,10,false);
        if !self.smoke{n::set_checked(self.h(AUTOSTART),auto_enabled());}
        Ok(())
    }
    fn rect(&self,id:u16,x:i32,y:i32,w:i32,h:i32){n::set_rect(self.h(id),x,y,w,h);}
    fn layout(&self){
        let (w,h)=n::window_size(self.hwnd);if w<10||h<10{return;}
        let s=|x|n::scale(self.hwnd,x);let pad=s(24);let gap=s(8);let body=w-2*pad;let bottom=h-s(27);
        n::active_nav(NAV+self.page);
        for (id,c) in &self.controls{
            let mut show=c.page.map_or(true,|p|p==self.page);
            if *id==NAV+WEB&&!self.web_visible{show=false;}
            if *id==REVIEW{show=self.page==EVEN&&ReviewMarker::new(&self.root).pending();}
            if *id==WEB_BUSY{show=self.page==WEB&&self.busy;}
            if WEB_PARENTS.contains(id){show=self.page==WEB&&!self.busy&&*id==WEB_PARENTS[self.web_page as usize];}
            if *id==WEB_DONE{show=self.page==WEB&&!self.busy&&self.web_page==Page::Correction;}
            if *id==WEB_STOP{show=self.page==WEB&&self.busy;}
            n::show(c.h,show);n::font(c.h,c.pt,c.bold);
        }
        let tabs:Vec<_>=(0..7u16).filter(|p|*p!=WEB||self.web_visible).collect();
        for (i,p) in tabs.iter().enumerate(){let x=w*i as i32/tabs.len() as i32;let right=w*(i as i32+1)/tabs.len() as i32;self.rect(NAV+*p,x+1,s(2),right-x-2,s(48));n::invalidate(self.h(NAV+*p));}
        self.rect(FOOTER,0,bottom,w,s(24));
        let top=s(65);
        self.rect(TITLE,pad,top,body,s(43));self.rect(SO_LABEL,pad,s(125),body,s(26));
        self.rect(SO,pad,s(151),body*3/4-gap,s(72));self.rect(SO_HINT,pad+body*3/4,s(178),body/4,s(40));
        self.rect(STATE,pad,s(245),body,s(46));
        let bw=(body-3*gap)/4;
        for (i,id) in [SHOW,READY,STOP,EXPORT_CORRECTION].iter().enumerate(){self.rect(*id,pad+i as i32*(bw+gap),s(307),bw,s(47));}
        let review=ReviewMarker::new(&self.root).pending();
        self.rect(REVIEW,pad,s(362),body,s(44));
        let details_y=if review{s(414)}else{s(366)};
        self.rect(DETAIL,pad,details_y,body,(bottom-details_y-gap).max(s(60)));
        let web_width=(w-6*gap)/5;
        for (i,id) in [WEB_PRINT,WEB_CORRECTION,WEB_SKU,WEB_HIDE,WEB_STOP].iter().enumerate(){self.rect(*id,gap+i as i32*(web_width+gap),s(55),web_width,s(38));}
        let browser_y=if self.web_page==Page::Correction{s(145)}else{s(100)};
        self.rect(WEB_DONE,gap,s(100),w-2*gap,s(40));self.rect(WEB_BUSY,pad,s(170),body,s(130));
        for id in WEB_PARENTS{self.rect(id,0,browser_y,w,(bottom-browser_y).max(1));}
        self.rect(INFO_TITLE,pad,top,body,s(48));
        self.rect(AUTOSTART,pad,s(125),body/2-gap,s(42));self.rect(CLEAR_BROWSER,pad+body/2,s(125),body/2,s(42));
        self.rect(INFO_NOTE,pad,s(174),body,s(57));
        let half=(body-gap)/2;let row=((bottom-s(125))/3).max(s(92));
        for (i,id) in [INFO_PURPOSE,INFO_PRIVACY,INFO_RECORDS,INFO_SESSION,INFO_SUPPORT].iter().enumerate(){
            self.rect(*id,pad+(i%2) as i32*(half+gap),s(125)+(i/2) as i32*row,if *id==INFO_SUPPORT{body}else{half},row-gap);
        }
        self.rect(SETTINGS_TITLE,pad,top,body,s(55));self.rect(SETTINGS_NOTE,pad,s(250),body,s(80));
        for (right,title,user_l,user,pass_l,pass,note,state,extra) in [
            (false,HY_TITLE,HY_USER_L,HY_USER,HY_PASS_L,HY_PASS,HY_NOTE,HY_STATE,HY_SESSION),
            (true,CLIENT_TITLE,CLIENT_USER_L,CLIENT_USER,CLIENT_PASS_L,CLIENT_PASS,CLIENT_NOTE,CLIENT_STATE,CLIENT_ACTIVATION)]{
            let x=pad+if right{body/2+gap}else{0};let col=body/2-gap;
            let fw=s(350).min(col-gap);
            self.rect(title,x,s(86),col,s(45));self.rect(user_l,x,s(145),col,s(24));self.rect(user,x,s(173),fw,s(35));
            self.rect(pass_l,x,s(225),col,s(24));self.rect(pass,x,s(253),fw,s(35));self.rect(note,x,s(302),col,s(42));self.rect(extra,x,s(350),col,s(42));
            let buttons=if right{[CLIENT_SAVE,CLIENT_CLEAR]}else{[HY_SAVE,HY_CLEAR]};let ww=s(172).min((col-gap)/2);
            self.rect(buttons[0],x,s(405),ww,s(41));self.rect(buttons[1],x+ww+gap,s(405),ww,s(41));
            if right{self.rect(ACTIVATE,x,s(457),ww,s(41));}else{self.rect(HY_LOGIN,x,s(457),ww,s(41));self.rect(HY_LOGOUT,x+ww+gap,s(457),ww,s(41));}
            self.rect(state,x,s(503),col,s(30));
        }
        self.rect(IMPORT_PROFILE,pad+body/2+gap,s(537),s(190),s(36));self.rect(PROFILE_STATE,pad,s(540),body/2-gap,s(44));
        self.rect(SKU_TITLE,pad,top,body-s(370),s(52));
        let sw=s(118);
        for (i,id) in [SKU_ADD,SKU_EDIT,SKU_DELETE].iter().enumerate(){self.rect(*id,w-pad-3*sw-2*gap+i as i32*(sw+gap),s(73),sw,s(43));}
        self.rect(SKU_STATE,pad,s(134),body,s(42));self.rect(SKU_GRID,pad,s(180),body,(bottom-s(180)-gap).max(1));
        if self.page==SKU{n::grid_widths(self.h(SKU_GRID),&[body*7/100,body*17/100,body*36/100,body*20/100,body*20/100-4]);}
        self.rect(HISTORY_TITLE,pad,top,body,s(48));self.rect(HISTORY_DATE_L,pad,s(130),s(75),s(31));self.rect(HISTORY_DATE,pad+s(79),s(124),s(170),s(38));
        self.rect(HISTORY_FOLDER,pad+s(270),s(124),s(235),s(38));self.rect(HISTORY_EXPORT,pad+s(515),s(124),s(145),s(38));
        self.rect(HISTORY_STATE,pad,s(168),body,s(30));self.rect(HISTORY_GRID,pad,s(201),body,(bottom-s(201)-gap).max(1));
        if self.page==HISTORY{n::grid_widths(self.h(HISTORY_GRID),&[body*9/100,body*20/100,body*19/100,body*35/100,body*17/100-4]);}
        if let Some(v)=self.views.as_ref(){let _=v.resize();}
    }
    fn status(&self,s:&str){n::set_text(self.h(STATE),s);n::set_text(self.h(DETAIL),s);}
    fn controls_state(&self){
        let review=ReviewMarker::new(&self.root).pending();
        for (id,c) in &self.controls{
            if (NAV..NAV+7).contains(id)||matches!(*id,SHOW|READY|EXPORT_CORRECTION|REVIEW|WEB_HIDE|WEB_PRINT|WEB_CORRECTION|WEB_SKU|WEB_DONE|AUTOSTART|CLEAR_BROWSER|IMPORT_PROFILE|HY_SAVE|HY_CLEAR|HY_LOGIN|HY_LOGOUT|CLIENT_SAVE|CLIENT_CLEAR|ACTIVATE|SKU_ADD|SKU_EDIT|SKU_DELETE|HISTORY_FOLDER|HISTORY_EXPORT|HISTORY_DATE|HY_USER|HY_PASS|CLIENT_USER|CLIENT_PASS){
                n::enable(c.h,*id!=HISTORY_EXPORT||n::get_text(self.h(HISTORY_STATE)).is_empty());
            }
        }
        let ready=self.ready.is_some()&&self.views.as_ref().is_some_and(|v|!v.failed()&&Some(v.generation())==self.ready);
        n::enable(self.h(SO),ready&&!review&&!self.busy&&self.startup.is_none());
        n::enable(self.h(READY),!ready&&!review&&!self.busy&&self.views.is_some());
        n::set_text(self.h(READY),if ready{"SUPRA ĐÃ SẴN SÀNG"}else{"SUPRA SẴN SÀNG"});
        n::set_text(self.h(SHOW),if self.web_visible{"ẨN TRÌNH DUYỆT"}else{"HIỆN TRÌNH DUYỆT"});
        n::enable(self.h(REVIEW),review);
        n::enable(self.h(STOP),true);n::enable(self.h(WEB_STOP),self.busy);
        if self.startup.is_some(){for id in [HY_SAVE,HY_CLEAR,HY_LOGIN,HY_LOGOUT,CLIENT_SAVE,CLIENT_CLEAR,ACTIVATE,IMPORT_PROFILE]{n::enable(self.h(id),false);}}
        self.layout();
    }
    fn set_busy(&mut self,on:bool,c:Option<Arc<AtomicBool>>){
        self.busy=on;n::busy(on,c);
        if on{
            let state=Rc::new(Cell::new((self.page,self.web_visible,self.web_page)));self.aux_state=Some(state.clone());
            let mut aux=Self{hwnd:self.hwnd,controls:self.controls.clone(),page:self.page,web_visible:self.web_visible,web_page:self.web_page,root:self.root.clone(),profile:self.profile.clone(),views:None,ready:None,busy:true,watch:self.watch.clone(),startup:None,redirects:0,last_redirect:Instant::now(),smoke:self.smoke,aux_state:None};
            n::auxiliary(Some(Box::new(move|id|{
                let result=aux.aux_command(id);
                state.set((aux.page,aux.web_visible,aux.web_page));
                if let Err(e)=result{n::toast(aux.hwnd,&e);}
            })));
        }else{
            n::auxiliary(None);
            if let Some(state)=self.aux_state.take(){let (p,w,b)=state.get();self.page=p;self.web_visible=w;self.web_page=b;}
            n::discard_commands();
            if let Some(v)=self.views.as_mut(){let _=v.show(if self.page==WEB{Some(self.web_page)}else{None});}
            if self.page==SKU{self.refresh_watch();}if self.page==HISTORY{self.refresh_history();}
        }
        self.controls_state();
    }
    fn aux_command(&mut self,id:u16)->Result<()>{
        if (NAV..NAV+7).contains(&id){self.page=id-NAV;if self.page==WEB{self.web_visible=true;}if self.page==HISTORY{self.refresh_history();}if self.page==SKU{self.refresh_watch();}self.layout();return Ok(());}
        match id{
            SHOW|WEB_HIDE=>{self.web_visible=!self.web_visible;self.page=if self.web_visible{WEB}else{EVEN};self.layout();Ok(())},
            SKU_ADD|SKU_EDIT|SKU_DELETE|HISTORY_DATE|HISTORY_FOLDER|HISTORY_EXPORT|EXPORT_CORRECTION|AUTOSTART=>self.command(id),
            _=>{n::toast(self.hwnd,"Nghiệp vụ đang chạy. Thao tác này dùng chung WMS hoặc phiên HY1; hãy thực hiện sau khi hoàn tất.");Ok(())}
        }
    }
    fn activate_tab(&mut self,page:u16)->Result<()>{
        if page==WEB{self.web_visible=true;}
        self.page=page;self.layout();
        if let Some(v)=self.views.as_mut(){v.show(if page==WEB{Some(self.web_page)}else{None})?;if page!=WEB{v.set_idle();}}
        if page==SKU{self.refresh_watch();}if page==HISTORY{self.refresh_history();}if page==ACCOUNT{self.refresh_accounts();}
        if page==EVEN{n::focus(self.h(SO));}
        if page!=WEB{unsafe{SetTimer(Some(self.hwnd),2,60_000,None);}}else{unsafe{let _=KillTimer(Some(self.hwnd),2);}}
        self.controls_state();Ok(())
    }
    fn reveal(&mut self)->Result<()>{self.web_page=Page::Print;self.activate_tab(WEB)}
    fn hide_browser(&mut self)->Result<()>{self.web_visible=false;self.activate_tab(EVEN)}
    fn start_browser(&mut self)->Result<()>{
        self.status("ĐANG KHỞI TẠO TRÌNH DUYỆT WMS");
        let cancel=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(cancel));
        let parents=WEB_PARENTS.map(|id|self.h(id));
        let result=Views::new(&self.root,parents);
        self.set_busy(false,None);
        self.views=Some(result?);self.ready=None;
        self.reveal()?;self.status("Đăng nhập WMS, kiểm tra máy in rồi bấm SUPRA SẴN SÀNG.");
        unsafe{SetTimer(Some(self.hwnd),1,1100,None);}
        Ok(())
    }
    fn startup_session(&mut self){
        let root=self.root.clone();let profile=self.profile.clone();let hwnd=self.hwnd.0 as usize;
        let(tx,rx)=mpsc::channel();
        self.startup=Some(rx);self.controls_state();
        thread::spawn(move||{
            let result=Gather::new(root,profile).and_then(|g|g.startup(&AtomicBool::new(false)).map(|_|())).map_err(|e|e.to_string());
            let _=tx.send(result);
            unsafe{let _=PostMessageW(Some(HWND(hwnd as *mut std::ffi::c_void)),WM_APP,WPARAM(0),LPARAM(0));}
        });
    }
    fn check_startup(&mut self){
        let result=match self.startup.as_ref().map(|r|r.try_recv()){Some(Ok(r))=>Some(r),Some(Err(mpsc::TryRecvError::Disconnected))=>Some(Err("Không hoàn tất khởi tạo phiên tập kết.".into())),_=>None};
        if let Some(result)=result{self.startup=None;self.refresh_accounts();self.controls_state();if let Err(e)=result{n::warn(self.hwnd,"Tài khoản tập kết",&e);}}
    }
    fn tick(&mut self,id:usize){
        self.check_startup();
        if id==2{unsafe{let _=KillTimer(Some(self.hwnd),2);}if !self.busy&&self.page!=WEB{if let Some(v)=&self.views{v.sleep_all();}}}
        if id==1&&!self.busy&&self.ready.is_none(){
            if let Some(v)=self.views.as_mut(){
                if let Ok(p)=v.printer_view(){
                    if let Ok(source)=p.source(){
                        if source.starts_with("https://wms-supra.winmart.vn/sft3/app/")&&!source.to_ascii_lowercase().contains("/login"){
                            let authenticated=p.eval("document.querySelectorAll('mat-toolbar#app-header app-header > button.mat-menu-trigger.m-r-5').length===1").ok()==Some(serde_json::Value::Bool(true));
                            if authenticated{
                                if source.trim_end_matches('/')==browser::LIST{unsafe{let _=KillTimer(Some(self.hwnd),1);}}
                                else if self.redirects<3&&self.last_redirect.elapsed()>Duration::from_secs(3){let _=p.navigate(browser::LIST);self.redirects+=1;self.last_redirect=Instant::now();}
                            }
                        }
                    }
                }
            }
        }
    }
    fn check_generation(&mut self){
        if self.busy{return;}
        if let Some(g)=self.ready{
            if self.views.as_ref().is_none_or(|v|v.failed()||v.generation()!=g){
                self.ready=None;self.status("Phiên WMS đã thay đổi. Đăng nhập và xác nhận SUPRA SẴN SÀNG.");let _=self.reveal();
                self.redirects=0;unsafe{SetTimer(Some(self.hwnd),1,1100,None);}self.controls_state();
            }
        }
    }
    fn manual_ready(&mut self)->Result<()>{
        let v=self.views.as_ref().ok_or_else(||"Trình duyệt WMS chưa khởi tạo. Hãy mở WMS trước.".to_string())?;
        if !v.authenticated()||v.failed(){return Err("Chưa đăng nhập WMS. Hãy kiểm tra trình duyệt trước.".into());}
        if !n::ask(self.hwnd,"SUPRA SẴN SÀNG · Xác nhận thủ công","Xác nhận anh đã đăng nhập WMS và tự kiểm tra/thiết lập máy in phù hợp.\n\nBỏ qua bước phần mềm tự chọn máy in để mở ô nhập SO. Lệnh in sẽ chỉ được gửi sau khi WMS vượt qua kiểm tra trạng thái đơn, phạm vi kiện và nút in.\n\nPhần mềm không xác nhận máy in vật lý đã hoạt động. Tiếp tục?"){return Ok(());}
        self.ready=Some(v.generation());unsafe{let _=KillTimer(Some(self.hwnd),1);}
        self.status("SUPRA SẴN SÀNG · Đã xác nhận thủ công · Nhập SO và Enter");self.web_visible=true;self.activate_tab(EVEN)?;n::focus(self.h(SO));Ok(())
    }
    fn print(&mut self)->Result<()>{
        if self.busy||self.startup.is_some(){return Ok(());}
        let generation=self.ready.ok_or_else(||"Chưa xác nhận SUPRA SẴN SÀNG hoặc máy in WMS. Không thể in tem.".to_string())?;
        let so=n::get_text(self.h(SO)).trim().to_uppercase();
        if !workflow::valid_so(&so){return Err("Mã SO không hợp lệ (5–50 ký tự A-Z, số, _ hoặc -).".into());}
        let c=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(c.clone()));
        let mut views=self.views.take().ok_or_else(||"Web WMS chưa sẵn sàng.".to_string())?;
        let mut ui=NativeOperator{owner:self.hwnd,status:self.h(STATE),detail:self.h(DETAIL)};
        let result=engine::run(&mut views,&so,generation,c.clone(),&mut ui,&self.profile);
        let stopped=c.load(std::sync::atomic::Ordering::Acquire);
        self.views=Some(views);self.set_busy(false,None);
        if result.is_ok(){n::set_text(self.h(SO),"");}
        else if let Err(e)=&result{self.status(&format!("CẢNH BÁO · {e}"));}
        if stopped{self.status(if ReviewMarker::new(&self.root).pending(){"ĐÃ DỪNG · Kiểm tra WMS trước khi mở khóa"}else{"ĐÃ DỪNG · Chưa gửi thêm lệnh in"});}
        self.check_generation();self.controls_state();
        if self.page==EVEN&&!ReviewMarker::new(&self.root).pending(){n::focus(self.h(SO));}
        if stopped{Ok(())}else{result}
    }
    fn review(&mut self)->Result<()>{
        if n::ask(self.hwnd,"Xác nhận kiểm tra WMS","Anh đã kiểm tra trực tiếp trên WMS rằng lệnh in hoặc sửa kiện trước đó không còn đang xử lý và sẽ không tự in lại SO cũ?\n\nChỉ mở khóa để nhập SO mới, không gửi lại lệnh in."){
            ReviewMarker::new(&self.root).clear()?;self.status("SẴN SÀNG · Đã kiểm tra WMS");n::set_text(self.h(SO),"");self.controls_state();
        }Ok(())
    }
    fn reset_browser(&mut self)->Result<()>{
        if !n::ask(self.hwnd,"XÁC NHẬN XÓA DỮ LIỆU TRÌNH DUYỆT","Xóa toàn bộ dữ liệu duyệt web, mật khẩu đã lưu, cookie, phiên đăng nhập và dữ liệu tạm trong hồ sơ WebView2 riêng của ứng dụng?\n\nLịch sử in tem, sửa kiện, danh sách SKU và phiên tập kết HY1 độc lập không bị xóa."){return Ok(());}
        let c=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(c));self.ready=None;
        let result=self.views.as_mut().ok_or_else(||"Trình duyệt chưa sẵn sàng.".to_string()).and_then(|v|v.reset_profile());
        self.set_busy(false,None);result?;self.reveal()?;self.redirects=0;unsafe{SetTimer(Some(self.hwnd),1,1100,None);}
        n::info(self.hwnd,"Đã xóa dữ liệu trình duyệt","Đã xóa dữ liệu duyệt web của ứng dụng. Hãy đăng nhập WMS để thiết lập lại.");Ok(())
    }
    fn import_profile(&mut self)->Result<()>{
        if self.startup.is_some(){return Err("Đang kiểm tra phiên HY1; vui lòng thử lại sau khi hoàn tất.".into());}
        let Some(source)=n::open_profile(self.hwnd)else{return Ok(());};
        Profile::install(&source,&self.profile).map_err(|e|e.to_string())?;self.refresh_accounts();n::info(self.hwnd,"Cấu hình HY1","Đã nạp cấu hình hợp lệ và lưu riêng trên máy. Bấm Đăng nhập / Kiểm tra.");Ok(())
    }
    fn refresh_accounts(&self){
        n::set_text(self.h(PROFILE_STATE),if Profile::load(&self.profile).is_ok(){"Cấu hình HY1: Đã cài đặt"}else{"Thiếu cấu hình HY1 · Bấm NẠP CẤU HÌNH HY1"});
        let s=Sessions::new(self.root.clone());
        for (slot,user,pass,state) in [(Slot::Hy1,HY_USER,HY_PASS,HY_STATE),(Slot::Client,CLIENT_USER,CLIENT_PASS,CLIENT_STATE)]{
            n::set_text(self.h(pass),"");
            match s.account(slot){
                Ok(Some(a))=>{n::set_text(self.h(user),&a.username);n::set_text(self.h(state),"Đã lưu tài khoản trên Windows.");}
                Ok(None)=>{n::set_text(self.h(user),"");n::set_text(self.h(state),"Chưa lưu tài khoản.");}
                Err(_)=>{n::set_text(self.h(user),"");n::set_text(self.h(state),"Không đọc được tài khoản đã lưu. Vui lòng nhập lại.");}
            }
        }
        n::set_text(self.h(HY_SESSION),if self.startup.is_some(){"Đang kiểm tra phiên HY1..."}else{s.status()});
        n::set_text(self.h(CLIENT_ACTIVATION),if s.activated(){"Máy đã được kích hoạt tập kết."}else{"Chưa kích hoạt máy."});
    }
    fn save_account(&self,slot:Slot)->Result<()>{
        let (user,pass)=match slot{Slot::Hy1=>(HY_USER,HY_PASS),Slot::Client=>(CLIENT_USER,CLIENT_PASS)};
        let username=n::get_text(self.h(user)).trim().to_string();let mut password=Zeroizing::new(n::get_text(self.h(pass)));n::set_text(self.h(pass),"");
        let s=Sessions::new(self.root.clone());
        if password.is_empty(){if let Some(old)=s.account(slot).map_err(safe)?{if old.username==username{*password=old.password.clone();}}}
        if username.is_empty()||password.is_empty(){return Err("Vui lòng nhập tên đăng nhập và mật khẩu.".into());}
        s.save_account(slot,&Account{username,password:password.to_string()}).map_err(|e|e.to_string())?;
        self.refresh_accounts();Ok(())
    }
    fn clear_account(&self,slot:Slot)->Result<()>{
        if n::ask(self.hwnd,"Tài khoản tập kết","Xóa thông tin tài khoản tập kết đã lưu trên máy?"){
            Sessions::new(self.root.clone()).clear_account(slot).map_err(|e|e.to_string())?;self.refresh_accounts();
        }Ok(())
    }
    fn activation(&self)->Result<()>{
        let mut d=n::Modal::new(self.hwnd,"Kích hoạt tập kết",420,195)?;
        d.label("Nhập mật khẩu kích hoạt",930,11,true,false,20,12,365,26)?;
        let e=n::edit(d.hwnd,"",931,12,ES_PASSWORD as u32,256)?;d.place(e,20,42,365,36);
        d.button("Xác nhận",n::OK,145,95,115,40)?;d.button("Hủy",n::EXIT,270,95,115,40)?;
        if d.wait(n::OK,None,Some(e))==n::OK{
            let pw=Zeroizing::new(n::get_text(e));n::set_text(e,"");
            let ok=Sessions::new(self.root.clone()).activate(&pw).map_err(safe)?;
            n::info(d.hwnd,"Kích hoạt tập kết",if ok{"Đã kích hoạt tập kết."}else{"Mật khẩu kích hoạt không đúng."});
        }drop(d);self.refresh_accounts();Ok(())
    }
    fn session_action(&mut self,login:bool)->Result<()>{
        if !login&&!n::ask(self.hwnd,"Đăng xuất tập kết","Đăng xuất phiên tập kết HY1? Phần mềm chỉ đăng nhập lại khi anh/chị chủ động yêu cầu."){return Ok(());}
        let c=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(c.clone()));
        n::set_text(self.h(HY_SESSION),if login{"Đang kiểm tra phiên HY1..."}else{"Đang đăng xuất HY1..."});
        let result=engine::gather_worker(self.root.clone(),self.profile.clone(),if login{engine::GatherOperation::Login}else{engine::GatherOperation::Logout},c);
        self.set_busy(false,None);self.refresh_accounts();result?;
        n::info(self.hwnd,"Tài khoản tập kết",if login{"Đăng nhập và kiểm tra truy cập HY1 thành công."}else{"Đã đăng xuất phiên tập kết HY1."});Ok(())
    }
    fn refresh_watch(&mut self){
        match store::read_watch(&self.root){
            Ok(rows)=>{
                let data=rows.iter().enumerate().map(|(i,r)|vec![(i+1).to_string(),r.sku.clone(),r.product_name.clone(),display_dt(&r.added_at),display_dt(&r.updated_at)]).collect::<Vec<_>>();
                n::grid_rows(self.h(SKU_GRID),&data);n::set_text(self.h(SKU_STATE),&format!("Danh sách lưu trên máy này: {} SKU. Chỉ đối chiếu khi quét SO; không sửa dữ liệu WMS.",rows.len()));self.watch=rows;
            }
            Err(_)=>{self.watch.clear();n::grid_rows(self.h(SKU_GRID),&[]);n::set_text(self.h(SKU_STATE),"Lỗi đọc danh sách SKU; kiểm tra tệp dữ liệu trước khi dùng. Không tự xóa dữ liệu.");}
        }
    }
    fn sku_change(&mut self,action:u16)->Result<()>{
        let selected=n::grid_selected(self.h(SKU_GRID)).and_then(|i|self.watch.get(i)).map(|r|r.sku.clone());
        if action!=SKU_ADD&&selected.is_none(){return Err("Chọn một dòng SKU trước khi thao tác.".into());}
        let mut rows=store::read_watch(&self.root).map_err(safe)?;
        if action==SKU_DELETE{
            if !n::ask(self.hwnd,"Xác nhận xóa","Xóa SKU đã chọn khỏi danh sách cần kiểm tra?"){return Ok(());}
            store::delete_watch(&mut rows,selected.as_deref().unwrap_or_default()).map_err(|_|"SKU không còn trong danh sách.".to_string())?;
        }else{
            let mut d=n::Modal::new(self.hwnd,if action==SKU_ADD{"Thêm SKU"}else{"Sửa SKU"},475,200)?;
            d.label("Mã SKU",930,11,false,false,23,13,425,25)?;
            let input=n::edit(d.hwnd,selected.as_deref().unwrap_or(""),931,15,ES_UPPERCASE as u32,50)?;
            d.place(input,23,43,425,38);d.button("LƯU",n::OK,220,111,110,40)?;d.button("HỦY",n::EXIT,337,111,110,40)?;
            loop{
                if d.wait(n::OK,None,Some(input))!=n::OK{return Ok(());}
                let code=store::normalize(&n::get_text(input));
                if !workflow::valid_code(&code,1){n::warn(d.hwnd,"SKU cần kiểm tra","SKU phải gồm 1–50 ký tự A-Z, 0-9, _ hoặc -.");continue;}
                let changed=if action==SKU_ADD{store::add_watch(&mut rows,&code,&now())}else{store::edit_watch(&mut rows,selected.as_deref().unwrap_or_default(),&code,&now())};
                if changed.is_err(){n::warn(d.hwnd,"SKU cần kiểm tra","SKU đã có trong danh sách hoặc không thể cập nhật.");continue;}break;
            }
        }
        store::write_watch(&self.root,&rows).map_err(safe)?;self.refresh_watch();Ok(())
    }
    fn refresh_history(&self){
        let result=n::get_date(self.h(HISTORY_DATE)).and_then(|day|BusinessStore::new(self.root.clone()).prints(day).map_err(safe));
        match result{
            Ok(rows)=>{
                let data=rows.iter().enumerate().map(|(i,r)|{let dt=store::timestamp(&r.confirmed_at).ok();vec![(i+1).to_string(),dt.map(|t|t.format("%d/%m/%Y").to_string()).unwrap_or_default(),dt.map(|t|t.format("%H:%M:%S").to_string()).unwrap_or_default(),r.so.clone(),r.cartons.to_string()]}).collect::<Vec<_>>();
                n::grid_rows(self.h(HISTORY_GRID),&data);n::set_text(self.h(HISTORY_STATE),"");n::enable(self.h(HISTORY_EXPORT),true);
            }
            Err(_)=>{n::grid_rows(self.h(HISTORY_GRID),&[]);n::set_text(self.h(HISTORY_STATE),"Không đọc được lịch sử ngày này. Dữ liệu gốc được giữ nguyên.");n::enable(self.h(HISTORY_EXPORT),false);}
        }
    }
    fn export_history(&mut self)->Result<()>{
        let day=n::get_date(self.h(HISTORY_DATE))?;
        let Some(path)=n::save_file(self.hwnd,"Xuất lịch sử in tem",&format!("SUPRA_Lich_Su_In_Tem_{}.xlsx",day.format("%Y%m%d")))else{return Ok(());};
        let root=self.root.clone();let outer=self.busy;if !outer{self.set_busy(true,None);}
        let result=worker(move||excel::print_day(&BusinessStore::new(root),&path,day).map_err(safe));
        if !outer{self.set_busy(false,None);}result?;n::info(self.hwnd,"Lịch sử in tem","Đã xuất lịch sử in tem.");Ok(())
    }
    fn export_correction(&mut self)->Result<()>{
        let store=BusinessStore::new(self.root.clone());
        if store.corrections(None,None).map_err(safe)?.is_empty(){n::info(self.hwnd,"Chưa có dữ liệu","Chưa có lịch sử sửa kiện được xác minh trên phiên bản hỗ trợ ghi nhận.");return Ok(());}
        let Some((from,to))=filter_dates(self.hwnd)?else{return Ok(());};
        let Some(path)=n::save_file(self.hwnd,"Xuất báo cáo sửa kiện",&format!("SUPRA_Bao_Cao_Sua_Kien_{}.xlsx",Local::now().format("%Y%m%d_%H%M%S")))else{return Ok(());};
        let outer=self.busy;if !outer{self.set_busy(true,None);}
        let result=worker(move||excel::corrections(&store,&path,from,to).map_err(safe));
        if !outer{self.set_busy(false,None);}let rows=result?;n::info(self.hwnd,"Xuất báo cáo sửa kiện",&format!("Đã xuất {rows} lượt sửa kiện ra Excel."));Ok(())
    }
    fn command(&mut self,id:u16)->Result<()>{
        if (NAV..NAV+7).contains(&id){return self.activate_tab(id-NAV);}
        match id{
            SO=>self.print(),SHOW=>if self.web_visible{self.hide_browser()}else{self.reveal()},READY=>self.manual_ready(),STOP=>{n::toast(self.hwnd,"Không có lượt in tem tự động đang chạy.");Ok(())},
            REVIEW=>self.review(),EXPORT_CORRECTION=>self.export_correction(),IMPORT_PROFILE=>self.import_profile(),
            WEB_HIDE=>self.hide_browser(),
            WEB_PRINT|WEB_CORRECTION|WEB_SKU=>{
                self.web_page=match id{WEB_PRINT=>Page::Print,WEB_CORRECTION=>Page::Correction,_=>Page::Sku};
                self.activate_tab(WEB)
            }
            WEB_DONE=>{self.hide_browser()?;self.status("Đã sửa xong trên WMS. Quét lại SO để kiểm tra số kiện và SKU.");Ok(())}
            AUTOSTART=>{let enabled=n::checked(self.h(AUTOSTART));if let Err(e)=set_auto(enabled){n::set_checked(self.h(AUTOSTART),auto_enabled());return Err(e);}Ok(())}
            CLEAR_BROWSER=>self.reset_browser(),HY_SAVE=>self.save_account(Slot::Hy1),HY_CLEAR=>self.clear_account(Slot::Hy1),CLIENT_SAVE=>self.save_account(Slot::Client),CLIENT_CLEAR=>self.clear_account(Slot::Client),
            HY_LOGIN=>self.session_action(true),HY_LOGOUT=>self.session_action(false),ACTIVATE=>self.activation(),
            SKU_ADD|SKU_EDIT|SKU_DELETE=>self.sku_change(id),
            HISTORY_DATE=>{self.refresh_history();Ok(())}
            HISTORY_FOLDER=>{let folder=self.root.join("PrintHistory");fs::create_dir_all(&folder).map_err(safe)?;std::process::Command::new("explorer.exe").arg(folder).spawn().map_err(safe)?;Ok(())}
            HISTORY_EXPORT=>self.export_history(),_=>Ok(())
        }
    }
}
fn display_dt(s:&str)->String{store::timestamp(s).map(|d|d.format("%d/%m/%Y %H:%M:%S").to_string()).unwrap_or_default()}
fn worker<T:Send+'static>(f:impl FnOnce()->Result<T>+Send+'static)->Result<T>{
    let(tx,rx)=mpsc::channel();thread::spawn(move||{let _=tx.send(f());});
    loop{match rx.try_recv(){Ok(r)=>return r,Err(mpsc::TryRecvError::Disconnected)=>return Err("Không hoàn thành được tác vụ.".into()),Err(mpsc::TryRecvError::Empty)=>{}}
        browser::pump()?;thread::sleep(Duration::from_millis(12));
    }
}
fn filter_dates(owner:HWND)->Result<Option<(Option<NaiveDate>,Option<NaiveDate>)>>{
    let mut d=n::Modal::new(owner,"Lọc báo cáo sửa kiện",480,260)?;
    let mode=n::combo(d.hwnd,930,&["Tất cả","Một ngày","Khoảng ngày"])?;d.place(mode,18,15,420,130);
    let from=n::date(d.hwnd,931)?;d.place(from,18,65,200,35);let to=n::date(d.hwnd,932)?;d.place(to,235,65,200,35);
    d.button("TIẾP TỤC XUẤT EXCEL",n::OK,18,128,230,45)?;d.button("HỦY",n::EXIT,260,128,175,45)?;
    loop{
        if d.wait(n::OK,None,Some(mode))!=n::OK{return Ok(None);}
        match n::combo_selected(mode){
            0=>return Ok(Some((None,None))),
            1=>{let a=n::get_date(from)?;return Ok(Some((Some(a),Some(a))));}
            _=>{let a=n::get_date(from)?;let b=n::get_date(to)?;if a>b{n::warn(d.hwnd,"Lọc báo cáo sửa kiện","Ngày kết thúc không được trước ngày bắt đầu.");continue;}return Ok(Some((Some(a),Some(b))));}
        }
    }
}
struct NativeOperator{owner:HWND,status:HWND,detail:HWND}
impl NativeOperator{fn update(&self,s:&str){n::set_text(self.status,s);n::set_text(self.detail,s);}}
impl engine::Operator for NativeOperator{
    fn status(&mut self,s:&str){self.update(s);}
    fn confirm(&mut self,data:&Confirmation)->Decision{
        match confirmation_dialog(self.owner,data){Ok(d)=>d,Err(e)=>{n::warn(self.owner,"Đối chiếu số kiện",&e);Decision::Exit}}
    }
    fn correction(&mut self,current:&str)->CorrectionDecision{
        match correction_dialog(self.owner,current){Ok(d)=>d,Err(e)=>{n::warn(self.owner,"Sửa số kiện",&e);CorrectionDecision::Exit}}
    }
}
impl printer::Operator for NativeOperator{
    fn progress(&mut self,s:&str){self.update(&format!("THIẾT LẬP MÁY IN · {s}"));}
    fn choose(&mut self,options:&[String],previous:&str)->Option<String>{
        let result=(||->Result<Option<String>>{
            let mut d=n::Modal::new(self.owner,"CHỌN MÁY IN WMS",640,540)?;
            d.label("CHỌN MÁY IN PHỤC VỤ NGHIỆP VỤ",930,16,true,true,15,14,595,50)?;
            d.label(&format!("Máy in WMS hiện tại: {}",if previous.is_empty(){"Chưa xác định"}else{previous}),931,11,false,false,18,68,590,45)?;
            let l=n::listbox(d.hwnd,n::MODAL_LIST)?;d.place(l,18,120,588,300);
            for s in options{n::list_add(l,s);}
            if !options.is_empty(){n::list_select(l,options.iter().position(|x|x==previous).unwrap_or(0));}
            d.button("SỬ DỤNG MÁY IN ĐÃ CHỌN",n::OK,18,432,380,50)?;d.button("HỦY",n::EXIT,410,432,196,50)?;
            if d.wait(n::OK,None,Some(l))!=n::OK{return Ok(None);}
            Ok(n::list_selected(l).and_then(|i|options.get(i)).cloned())
        })();match result{Ok(v)=>v,Err(e)=>{n::warn(self.owner,"Chọn máy in",&e);None}}
    }
}
fn confirmation_dialog(owner:HWND,data:&Confirmation)->Result<Decision>{
    let mut d=n::Modal::new(owner,"IN TEM CHẴN · ĐỐI CHIẾU SỐ KIỆN",990,630)?;
    d.label(&data.heading,if !data.can_print||!data.matches.is_empty(){915}else{913},22,true,true,18,16,944,65)?;
    d.label(&data.count,if data.can_print&&data.matches.is_empty(){910}else{911},49,true,true,18,86,944,112)?;
    let warning=if data.matches.is_empty(){"KHÔNG CÓ SKU CẦN CẢNH BÁO".into()}else{format!("CẢNH BÁO · {} SKU CẦN KIỂM TRA · BẮT BUỘC ĐỐI CHIẾU HÀNG",data.matches.len())};
    d.label(&warning,if data.matches.is_empty(){913}else{912},14,true,true,18,205,944,40)?;
    if data.matches.is_empty(){
        d.label(&format!("Đã đối chiếu {} dòng SKU. Kiểm tra số kiện thực tế trước khi in.\n\n{}",data.total_rows,data.instructions),931,12,false,true,22,257,935,190)?;
    }else{
        let grid=n::grid(d.hwnd,932,&[("SKU",180),("Tên sản phẩm",350),("PCB",90),("SL Đặt",145),("Base Unit",150)])?;
        d.place(grid,20,247,940,185);
        let rows=data.matches.iter().map(|m|vec![m.sku.clone(),m.product_name.clone(),m.pcb.clone(),m.ordered_quantity.clone(),m.base_unit.clone()]).collect::<Vec<_>>();
        n::grid_rows(grid,&rows);n::warning_grid(grid);d.label(&data.instructions,931,10,false,true,20,440,940,60)?;
    }
    if data.can_print{
        d.button("OK · IN TEM",n::OK,20,516,302,65)?;d.button("SỬA SỐ KIỆN",n::BACK,335,516,302,65)?;d.button("THOÁT",n::EXIT,650,516,310,65)?;
    }else{d.button("SỬA SỐ KIỆN",n::BACK,20,516,460,65)?;d.button("THOÁT",n::EXIT,493,516,467,65)?;}
    Ok(match d.wait(if data.can_print&&data.matches.is_empty(){n::OK}else{n::EXIT},None,None){n::OK if data.can_print=>Decision::Print,n::BACK=>Decision::Correct,_=>Decision::Exit})
}
fn correction_dialog(owner:HWND,current:&str)->Result<CorrectionDecision>{
    let mut d=n::Modal::new(owner,"IN TEM CHẴN · SỬA SỐ KIỆN",940,650)?;
    d.label("NHẬP SỐ KIỆN CẦN SỬA",930,22,true,true,20,12,892,58)?;
    d.label(&format!("Số kiện WMS hiện tại: {current}"),931,17,false,true,20,72,892,48)?;
    d.label("Số kiện đúng sau khi đối chiếu phiếu kiểm",932,16,true,false,24,127,880,39)?;
    let qty=n::edit(d.hwnd,"",933,33,ES_CENTER as u32|ES_NUMBER as u32,7)?;d.place(qty,58,169,812,85);
    d.label("LÝ DO SỬA KIỆN (bắt buộc, tối đa 300 ký tự)",934,16,true,false,24,270,884,40)?;
    let reason=n::edit(d.hwnd,"",935,17,ES_MULTILINE as u32|ES_AUTOVSCROLL as u32|ES_WANTRETURN as u32,300)?;d.place(reason,26,316,880,192);
    d.button("XÁC NHẬN SỬA",n::OK,24,523,284,65)?;d.button("QUAY LẠI",n::BACK,318,523,284,65)?;d.button("THOÁT",n::EXIT,612,523,294,65)?;
    let mut focus=qty;
    loop{
        match d.wait_cancel(n::OK,n::BACK,Some(reason),Some(focus)){
            n::BACK=>return Ok(CorrectionDecision::Back),n::EXIT=>return Ok(CorrectionDecision::Exit),
            _=>{
                let value=n::get_text(qty).trim().parse::<u32>().ok().filter(|q|(1..=999999).contains(q));
                let Some(q)=value else{n::warn(d.hwnd,"SỐ KIỆN KHÔNG HỢP LỆ","Số kiện phải là số nguyên dương từ 1 đến 999999.");focus=qty;continue;};
                let text=n::get_text(reason).split_whitespace().collect::<Vec<_>>().join(" ");
                if !workflow::correction_valid(q,&text)||text.chars().any(char::is_control){n::warn(d.hwnd,"CHƯA CÓ LÝ DO","Nhập lý do sửa kiện tối thiểu 3 và tối đa 300 ký tự.");focus=reason;continue;}
                return Ok(CorrectionDecision::Submit(q,text));
            }
        }
    }
}
fn auto_key()->std::io::Result<winreg::RegKey>{
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Run",winreg::enums::KEY_READ|winreg::enums::KEY_SET_VALUE)
}
fn auto_enabled()->bool{winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run").and_then(|k|k.get_value::<String,_>("WmsPackingAssistant")).is_ok()}
fn set_auto(on:bool)->Result<()>{
    let key=auto_key().map_err(|_|"Không thể thay đổi tự khởi động. Chính sách công ty có thể giới hạn mục này.".to_string())?;
    let result=if on{let path=std::env::current_exe().map_err(safe)?;key.set_value("WmsPackingAssistant",&format!("\"{}\"",path.display()))}
        else{match key.delete_value("WmsPackingAssistant"){Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),r=>r}};
    result.map_err(|_|"Không thể thay đổi tự khởi động. Chính sách công ty có thể giới hạn mục này.".into())
}
pub fn run()->Result<()>{
    let web_smoke=std::env::args().any(|a|a=="--webview-smoke");
    let smoke=web_smoke||std::env::args().any(|a|a=="--ui-smoke");
    unsafe{CoInitializeEx(None,COINIT_APARTMENTTHREADED).ok().map_err(|_|"Không khởi tạo được COM của Windows.".to_string())?;}
    let result=(||{
        n::initialize()?;
        let temp=if smoke{Some(tempfile::tempdir().map_err(safe)?)}else{None};
        let root=match temp.as_ref(){Some(t)=>t.path().to_path_buf(),None=>store::root().map_err(safe)?};
        fs::create_dir_all(&root).map_err(safe)?;
        let _lock=fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).share_mode(0).open(root.join("even-agent-v2.lock")).map_err(|_|"Phần mềm đang chạy ở một cửa sổ khác.".to_string())?;
        let mut app=App::create(root,smoke)?;
        n::show(app.hwnd,true);
        if smoke{
            // Synthetic UI smoke: no WMS, no account, no production data.
            for p in 0..7{app.page=p;app.layout();if n::window_size(app.hwnd).0==0{return Err("UI_SMOKE_SIZE".into());}}
            if n::get_text(app.h(NAV+EVEN))!="IN TEM CHẴN"||n::get_text(app.h(FOOTER))!=CREDIT{return Err("UI_SMOKE_LABEL".into());}
            let d=n::Modal::new(app.hwnd,"Kiểm tra giao diện",480,200)?;drop(d);
            if web_smoke{
                let env=browser::Environment::create(&app.root.join("synthetic-webview"))?;
                let mut views=Vec::new();
                for (i,page) in [Page::Print,Page::Correction,Page::Sku].into_iter().enumerate(){
                    let view=env.open(app.h(WEB_PARENTS[i]),page)?;
                    view.bounds(640,480)?;view.visible(false)?;view.resume()?;view.smoke_eval()?;
                    let _=view.suspend_idle()?;view.resume()?;views.push(view);
                }
                views[0].clear_profile(false)?;views[0].clear_profile(true)?;drop(views);drop(env);
            }
            unsafe{let _=DestroyWindow(app.hwnd);}return Ok(());
        }
        if auto_enabled(){if set_auto(true).is_err(){n::warn(app.hwnd,"Tự khởi động","Không cập nhật được đường dẫn tự khởi động sang phiên bản mới.");}}
        if let Err(e)=app.start_browser(){app.status("Không khởi động được WMS. Cần WebView2 Runtime.");n::warn(app.hwnd,"Lỗi trình duyệt",&e);}
        app.startup_session();
        let mut msg=MSG::default();
        'main:loop{
            while let Some(event)=n::event(){
                match event{
                    n::Event::Command(id)=>{if let Err(e)=app.command(id){n::warn(app.hwnd,PRODUCT_NAME,&e);}}
                    n::Event::Resize=>app.layout(),
                    n::Event::Tick(id)=>app.tick(id),
                    n::Event::Close=>{
                        if app.startup.is_some(){n::warn(app.hwnd,"Tài khoản tập kết","Đang xử lý phiên tập kết. Vui lòng hoàn tất thao tác trước khi đóng.");}
                        else{break 'main;}
                    }
                }
                app.check_generation();app.check_startup();
            }
            let got=unsafe{GetMessageW(&mut msg,None,0,0)}.0;
            if got<=0{break;}
            if msg.message==WM_KEYDOWN&&msg.hwnd==app.h(SO)&&msg.wParam.0==VK_RETURN.0 as usize{
                if let Err(e)=app.print(){n::warn(app.hwnd,"IN TEM CHẴN · Cần xác nhận",&e);}
            }else{unsafe{let _=TranslateMessage(&msg);DispatchMessageW(&msg);}}
            app.check_generation();app.check_startup();
        }
        app.views.take();unsafe{let _=DestroyWindow(app.hwnd);}Ok(())
    })();
    unsafe{CoUninitialize();}result
}
