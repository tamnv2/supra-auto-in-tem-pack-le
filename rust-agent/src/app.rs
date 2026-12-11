//! Native application binding. Even operation only. No recorder, logs or online updater.
use crate::{native as n,browser::{self,Page},engine::{self,Views,Confirmation,Decision,CorrectionDecision,ReviewMarker},printer,storage,store::{self,WatchItem,BusinessStore},session::{Sessions,Slot,Account},gather::{Gather,Profile},excel,workflow,PRODUCT_NAME,CREDIT};
use chrono::{Local,NaiveDate,SecondsFormat,Timelike};
use std::{cell::Cell,rc::Rc,collections::HashMap,fs,path::{Path,PathBuf},os::windows::fs::OpenOptionsExt,sync::{Arc,atomic::AtomicBool,mpsc},thread,time::{Instant,Duration}};
use windows::Win32::{Foundation::{HWND,WPARAM,LPARAM},System::Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED},UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::VK_RETURN}};
use zeroize::Zeroizing;
type Result<T>=std::result::Result<T,String>;
fn safe(_:impl std::fmt::Display)->String{"Không đọc hoặc ghi được dữ liệu trên máy. Kiểm tra quyền ghi và dung lượng ổ đĩa.".into()}
fn now()->String{Local::now().to_rfc3339_opts(SecondsFormat::Millis,false)}
const EVEN:u16=0;const WEB:u16=1;const INFO:u16=6;const SETTINGS:u16=2;const SKU:u16=4;
const PAGES:[u16;5]=[EVEN,WEB,SETTINGS,SKU,INFO];
fn nav_page(id:u16)->Option<u16>{id.checked_sub(NAV).filter(|p|PAGES.contains(p))}
const NAV:u16=100;const FOOTER:u16=190;
const SO:u16=200;const SHOW:u16=201;const READY:u16=202;const STOP:u16=203;const EXPORT_CORRECTION:u16=204;const REVIEW:u16=205;
const WEB_HIDE:u16=220;const WEB_PRINT:u16=221;const WEB_CORRECTION:u16=222;const WEB_SKU:u16=223;const WEB_DONE:u16=224;const WEB_STOP:u16=225;
const WEB_LOCK:u16=226;
const WEB_PARENTS:[u16;3]=[230,231,232];
const THEME_AUTO:u16=245;const THEME_LIGHT:u16=246;const THEME_DARK:u16=247;const THEME_LABEL:u16=1048;
const STORAGE:u16=248;
const AUTOSTART:u16=240;const CLEAR_BROWSER:u16=241;const PROFILE_STATE:u16=1046;const WEB_BUSY:u16=1047;
const HY_USER:u16=270;const HY_PASS:u16=271;const HY_SAVE:u16=272;const HY_CLEAR:u16=273;const HY_LOGIN:u16=274;const HY_LOGOUT:u16=275;
const CLIENT_USER:u16=280;const CLIENT_PASS:u16=281;const CLIENT_SAVE:u16=282;const CLIENT_CLEAR:u16=283;const ACTIVATE:u16=284;
const SKU_ADD:u16=301;const SKU_EDIT:u16=302;const SKU_DELETE:u16=303;const SKU_GRID:u16=310;const HISTORY_DATE:u16=320;const HISTORY_FOLDER:u16=321;const HISTORY_EXPORT:u16=322;const HISTORY_GRID:u16=323;
const SO_LABEL:u16=1001;const STATE:u16=1003;const ACCOUNTS_TITLE:u16=1005;
const INFO_TITLE:u16=1010;const INFO_SECTION:u16=1011;const INFO_NOTE:u16=1016;const INFO_BODY:u16=335;
const INFO_FIRST:u16=330;
const INFO_SECTIONS:[(&str,&str,&str);5]=[
("Mục đích & cam kết","01. MỤC ĐÍCH VÀ CAM KẾT PHI THƯƠNG MẠI","Hỗ trợ nghiệp vụ hàng chẵn là sáng kiến cá nhân của tamnv2 – Pick Pack 1291, hình thành từ nhu cầu thực tế trong công việc. Công cụ hướng tới giảm thao tác lặp lại, hỗ trợ đối chiếu thông tin SO, SKU, số kiện và chuẩn hóa lịch sử nghiệp vụ. Phần mềm không thay thế WMS, quy trình kiểm soát hoặc trách nhiệm xác nhận của người vận hành.\r\n\r\nPhần mềm được cung cấp hoàn toàn miễn phí, không nhằm mục đích thương mại, không thu phí sử dụng, không quảng cáo, không bán dữ liệu và không yêu cầu mua gói dịch vụ. Việc phát triển xuất phát từ tinh thần chủ động cải tiến công việc, không nhằm trục lợi cá nhân hoặc tạo lợi ích tài chính từ người dùng.\r\n\r\nĐây là công cụ hỗ trợ độc lập, không phải sản phẩm chính thức của doanh nghiệp hay nhà cung cấp WMS. Việc sử dụng cần phù hợp phạm vi được doanh nghiệp cho phép và không làm thay đổi chính sách quản trị, phân quyền hoặc quy trình nghiệp vụ hiện hành."),
("Bảo mật & riêng tư","02. BẢO MẬT VÀ QUYỀN RIÊNG TƯ","Ứng dụng không tích hợp cơ chế ghi hình màn hình, theo dõi hoạt động cá nhân, thu thập nhật ký kỹ thuật từ người dùng, quảng cáo hoặc gửi telemetry về người phát triển. Không có dịch vụ cloud riêng để nhận dữ liệu nghiệp vụ. Mã nguồn được công khai trên GitHub để có thể đối chiếu cách hoạt động; dữ liệu thực tế của kho và thông tin xác thực không được đưa vào mã nguồn công khai.\r\n\r\nThông tin tài khoản tập kết và phiên được bảo vệ bằng cơ chế DPAPI của Windows tại máy. Công cụ không đọc hoặc xuất mật khẩu đã lưu trong trình duyệt. WebView2 sử dụng hồ sơ trình duyệt riêng; người sử dụng có thể chủ động xóa dữ liệu trình duyệt trong Cài đặt. Cấu hình kết nối HY1 nhúng trong bản phát hành không phải bí mật xác thực và không chứa mật khẩu, token hoặc client secret.\r\n\r\nKhông có biện pháp bảo mật nào tuyệt đối: người dùng cần bảo vệ tài khoản Windows, không chia sẻ thông tin đăng nhập, không sao chép dữ liệu nghiệp vụ ra ngoài phạm vi cho phép và tuân thủ chính sách bảo mật của doanh nghiệp."),
("Dữ liệu nghiệp vụ","03. DỮ LIỆU NGHIỆP VỤ VÀ LƯU TRỮ","Ứng dụng chỉ lưu tại máy những dữ liệu cần thiết để phục vụ chức năng đã công bố: lịch sử in tem (SO, số kiện, thời điểm ghi nhận), lịch sử sửa kiện (số kiện trước và sau, SKU ảnh hưởng, lý do), danh sách SKU cần kiểm tra, cài đặt và thông tin xác thực tập kết đã được bảo vệ. Thư mục nghiệp vụ mặc định nằm trong LocalAppData của tài khoản Windows; người dùng có thể chủ động chuyển sang ổ NTFS cục bộ trong Cài đặt.\r\n\r\nLịch sử được dùng để tra cứu, đối chiếu và xuất báo cáo Excel khi người dùng chủ động yêu cầu. Không tự động gửi các báo cáo hoặc dữ liệu đã lưu cho người phát triển. Dữ liệu trình duyệt, dữ liệu nghiệp vụ và phiên tập kết được quản lý riêng; xóa dữ liệu trình duyệt không xóa lịch sử in tem hoặc sửa kiện.\r\n\r\nLịch sử in phản ánh việc phần mềm ghi nhận lệnh nghiệp vụ, không phải chứng nhận tem đã in thành công trên máy in vật lý. Người sử dụng chịu trách nhiệm kiểm tra kết quả thực tế, lưu trữ và chia sẻ báo cáo đúng quy định. Nên sao lưu dữ liệu nghiệp vụ khi ứng dụng đã đóng trước khi nâng cấp."),
("Kết nối & tài khoản","04. KẾT NỐI, TÀI KHOẢN VÀ PHIÊN LÀM VIỆC","Ứng dụng sử dụng WebView2 để thao tác trên WMS và kết nối API tập kết HY1 khi nghiệp vụ yêu cầu. Các kết nối này phục vụ trực tiếp công việc; phần mềm không có máy chủ riêng để đồng bộ dữ liệu, không tự gọi dịch vụ quảng cáo và không tự cập nhật. Bản phát hành được người dùng tải chủ động từ GitHub. Thành phần Windows/WebView2 và hệ thống WMS chịu chính sách riêng của nhà cung cấp và doanh nghiệp.\r\n\r\nNgười dùng đăng nhập bằng tài khoản được cấp hợp lệ, tự xác nhận máy in và chịu trách nhiệm về quyền truy cập của mình. Công cụ không cấp thêm quyền, không yêu cầu quyền quản trị Windows và không được sử dụng để vượt qua chính sách kiểm soát truy cập. Phiên tập kết được duy trì theo cơ chế đã lưu; chỉ đăng xuất theo yêu cầu hoặc khi hệ thống thu hồi phiên.\r\n\r\nNút X thu ứng dụng xuống khay hệ thống, giữ nguyên phiên và dữ liệu đang xử lý. Mở lại từ biểu tượng khay; chọn Thoát ở menu chuột phải để kết thúc khi không có nghiệp vụ đang chạy."),
("Minh bạch & hỗ trợ","05. MINH BẠCH, GIỚI HẠN VÀ HỖ TRỢ","Mã nguồn và các bản phát hành được công khai tại github.com/tamnv2/supra-auto-in-tem-pack-le. Mỗi bản phát hành có phiên bản và mã SHA256 để đối chiếu tính toàn vẹn. Việc công khai nhằm giúp người sử dụng và người quản lý hiểu chức năng, phạm vi xử lý và thay đổi qua từng phiên bản. Không công khai thông tin xác thực hoặc dữ liệu thực tế của người dùng.\r\n\r\nCông cụ được phát triển trên cơ sở hỗ trợ công việc, không phải cam kết dịch vụ thương mại hay bảo đảm vận hành không lỗi. Kiểm thử tự động sử dụng dữ liệu giả lập; kết quả thực tế phụ thuộc WMS, mạng, máy in và môi trường Windows. Khi lệnh chưa được xác minh, phần mềm yêu cầu đối chiếu trực tiếp thay vì tự gửi lại.\r\n\r\nMọi góp ý về giao diện, hiệu năng, bảo mật và nghiệp vụ đều được tiếp nhận nhằm cải thiện công cụ. Nếu phát hiện sai lệch, cần dừng thao tác, kiểm tra WMS và thông báo cho người phát triển; không gửi mật khẩu, token hoặc dữ liệu nội bộ lên kênh công khai.\r\n\r\nPhát triển hệ thống - tamnv2 Pick Pack 1291")
];
const SETTINGS_TITLE:u16=1020;const SETTINGS_NOTE:u16=1021;
const HY_TITLE:u16=1030;const HY_USER_L:u16=1031;const HY_PASS_L:u16=1032;const HY_NOTE:u16=1033;const HY_STATE:u16=1034;const HY_SESSION:u16=1035;
const CLIENT_TITLE:u16=1040;const CLIENT_USER_L:u16=1041;const CLIENT_PASS_L:u16=1042;const CLIENT_NOTE:u16=1043;const CLIENT_STATE:u16=1044;const CLIENT_ACTIVATION:u16=1045;
const SKU_TITLE:u16=1050;const SKU_STATE:u16=1051;const HISTORY_TITLE:u16=1060;const HISTORY_DATE_L:u16=1061;const HISTORY_STATE:u16=1062;
#[derive(Clone)]
struct Widget{h:HWND,page:Option<u16>,pt:i32,bold:bool}
struct App{
    hwnd:HWND,controls:HashMap<u16,Widget>,page:u16,web_visible:bool,web_page:Page,
    root:PathBuf,views:Option<Views>,ready:Option<u64>,busy:bool,
    watch:Vec<WatchItem>,startup:Option<mpsc::Receiver<Result<()>>>,redirects:u8,last_redirect:Instant,printer_stage:u8,printer_started:Option<Instant>,
    smoke:bool,restart:bool,aux_state:Option<Rc<Cell<(u16,bool,Page)>>>,manual_lock:bool,display:Option<engine::ViewDisplay>
}
impl App{
    fn create(root:PathBuf,smoke:bool)->Result<Self>{
        let hwnd=n::main_window(&format!("{PRODUCT_NAME} | {}",env!("CARGO_PKG_VERSION")))?;
        let manual_lock=fs::read_to_string(root.join("browser-lock.txt")).map(|v|v.trim()=="1").unwrap_or(false);
        let mut a=Self{hwnd,controls:HashMap::new(),page:WEB,web_visible:true,web_page:Page::Print,root,views:None,ready:None,busy:false,watch:vec![],startup:None,redirects:0,last_redirect:Instant::now()-Duration::from_secs(5),printer_stage:0,printer_started:None,smoke,restart:false,aux_state:None,manual_lock,display:None};
        let mode=fs::read_to_string(a.root.join("ui-theme.txt")).ok().and_then(|v|v.trim().parse::<u16>().ok()).filter(|m|(245..=247).contains(m)).unwrap_or(THEME_AUTO);
        n::set_theme(a.hwnd,mode,Local::now().hour());a.compose()?;a.layout();a.refresh_accounts();a.refresh_watch();a.refresh_history();a.controls_state();Ok(a)
    }
    fn insert(&mut self,id:u16,page:Option<u16>,h:HWND,pt:i32,bold:bool){self.controls.insert(id,Widget{h,page,pt,bold});}
    fn h(&self,id:u16)->HWND{self.controls[&id].h}
    fn l(&mut self,p:Option<u16>,id:u16,text:&str,pt:i32,bold:bool,center:bool)->Result<()>{
        let h=n::label(self.hwnd,text,id,pt,bold,center)?;self.insert(id,p,h,pt,bold);Ok(())
    }
    fn b(&mut self,p:Option<u16>,id:u16,text:&str)->Result<()>{let h=n::button(self.hwnd,text,id)?;self.insert(id,p,h,10,true);Ok(())}
    fn e(&mut self,p:u16,id:u16,text:&str,pt:i32,style:u32,max:usize)->Result<()>{let h=n::edit(self.hwnd,text,id,pt,style,max)?;self.insert(id,Some(p),h,pt,pt>16);Ok(())}
    fn compose(&mut self)->Result<()>{
        for (page,label) in [(EVEN,"IN TEM CHẴN"),(WEB,"TRÌNH DUYỆT WMS"),(SETTINGS,"CÀI ĐẶT"),(SKU,"SKU CẦN KIỂM TRA"),(INFO,"THÔNG TIN PHẦN MỀM")]{self.b(None,NAV+page,label)?;}
        self.l(None,FOOTER,CREDIT,9,false,true)?;
        self.l(Some(EVEN),SO_LABEL,"MÃ SO",12,true,false)?;self.e(EVEN,SO,"",23,ES_UPPERCASE as u32,50)?;
        self.l(Some(EVEN),STATE,"CHỜ THIẾT LẬP MÁY IN · Đăng nhập và chọn máy in WMS",12,true,false)?;
        for (id,text) in [(SHOW,"ẨN TRÌNH DUYỆT"),(READY,"SUPRA SẴN SÀNG"),(STOP,"DỪNG IN TEM"),(EXPORT_CORRECTION,"XUẤT BÁO CÁO SỬA KIỆN"),(REVIEW,"ĐÃ KIỂM TRA WMS · MỞ KHÓA")]{self.b(Some(EVEN),id,text)?;}
        for (id,text) in [(WEB_PRINT,"WMS · KIỆN HÀNG"),(WEB_CORRECTION,"WMS · SỬA KIỆN"),(WEB_SKU,"WMS · THÔNG TIN CHÍNH"),(WEB_HIDE,"ẨN TRÌNH DUYỆT"),(WEB_DONE,"ĐÃ SỬA XONG · KIỂM TRA LẠI SO"),(WEB_STOP,"DỪNG IN TEM"),(WEB_LOCK,"KHÓA TRÌNH DUYỆT")]{self.b(Some(WEB),id,text)?;}
        for id in WEB_PARENTS{let h=n::browser_parent(self.hwnd,id)?;self.insert(id,Some(WEB),h,10,false);}
        self.l(Some(INFO),INFO_TITLE,"THÔNG TIN VÀ BẢO MẬT PHẦN MỀM",21,true,false)?;
        let h=n::checkbox(self.hwnd,"Tự chạy khi đăng nhập Windows",AUTOSTART)?;self.insert(AUTOSTART,Some(SETTINGS),h,11,true);
        self.b(Some(SETTINGS),CLEAR_BROWSER,"XÓA DỮ LIỆU TRÌNH DUYỆT")?;
        self.b(Some(SETTINGS),STORAGE,"QUẢN LÝ DỮ LIỆU LƯU TRỮ")?;
        self.l(Some(SETTINGS),THEME_LABEL,"Giao diện",11,true,false)?;
        for (id,title) in [(THEME_AUTO,"Tự động · 06–18h"),(THEME_LIGHT,"Luôn sáng"),(THEME_DARK,"Luôn tối")]{self.b(Some(SETTINGS),id,title)?;}
        self.l(Some(SETTINGS),INFO_NOTE,"Xóa dữ liệu trình duyệt sẽ đăng xuất WMS và xóa mật khẩu WebView2 đã lưu. Lịch sử in tem, sửa kiện và tài khoản tập kết độc lập được giữ nguyên.",10,false,false)?;
        for (i,(name,_,_)) in INFO_SECTIONS.iter().enumerate(){self.b(Some(INFO),INFO_FIRST+i as u16,name)?;}
        self.l(Some(INFO),INFO_SECTION,INFO_SECTIONS[0].1,18,true,false)?;
        self.e(INFO,INFO_BODY,INFO_SECTIONS[0].2,12,ES_READONLY as u32|ES_MULTILINE as u32|ES_AUTOVSCROLL as u32|WS_VSCROLL.0,0)?;
        n::active_info(INFO_FIRST);
        self.l(Some(SETTINGS),SETTINGS_TITLE,"CÀI ĐẶT CHUNG",18,true,false)?;
        self.l(Some(SETTINGS),ACCOUNTS_TITLE,"TÀI KHOẢN TẬP KẾT",18,true,false)?;
        self.l(Some(SETTINGS),SETTINGS_NOTE,"Thiết lập máy in trực tiếp trên WMS, sau đó xác nhận SUPRA SẴN SÀNG.",11,false,false)?;
        self.l(Some(SETTINGS),PROFILE_STATE,"",10,false,false)?;
        self.l(Some(WEB),WEB_BUSY,"",10,false,false)?;
        for (id,text,pt,bold) in [(HY_TITLE,"Kho HY1",18,true),(HY_USER_L,"Tên đăng nhập",10,false),(HY_PASS_L,"Mật khẩu",10,false),(HY_NOTE,"Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",10,false),(HY_STATE,"Chưa lưu tài khoản.",10,false),(HY_SESSION,"Chưa có phiên tập kết HY1",10,true),(CLIENT_TITLE,"Xác thực tập kết",18,true),(CLIENT_USER_L,"Định danh client được cấp",10,false),(CLIENT_PASS_L,"OAuth client secret",10,false),(CLIENT_NOTE,"Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",10,false),(CLIENT_STATE,"Chưa lưu tài khoản.",10,false),(CLIENT_ACTIVATION,"Chưa kích hoạt máy.",10,true)]{self.l(Some(SETTINGS),id,text,pt,bold,false)?;}
        self.e(SETTINGS,HY_USER,"",11,0,256)?;self.e(SETTINGS,HY_PASS,"",11,ES_PASSWORD as u32,512)?;
        self.e(SETTINGS,CLIENT_USER,"",11,0,256)?;self.e(SETTINGS,CLIENT_PASS,"",11,ES_PASSWORD as u32,512)?;
        for (id,text) in [(HY_SAVE,"Lưu tài khoản"),(HY_CLEAR,"Xóa tài khoản"),(HY_LOGIN,"Đăng nhập / Kiểm tra"),(HY_LOGOUT,"Đăng xuất"),(CLIENT_SAVE,"Lưu tài khoản"),(CLIENT_CLEAR,"Xóa tài khoản"),(ACTIVATE,"Kích hoạt máy")]{self.b(Some(SETTINGS),id,text)?;}
        self.l(Some(SKU),SKU_TITLE,"SKU CẦN KIỂM TRA",20,true,false)?;
        for (id,text) in [(SKU_ADD,"THÊM"),(SKU_EDIT,"SỬA"),(SKU_DELETE,"XÓA")]{self.b(Some(SKU),id,text)?;}
        self.l(Some(SKU),SKU_STATE,"Danh sách lưu trên máy này.",10,false,false)?;
        let h=n::grid(self.hwnd,SKU_GRID,&[("STT",70),("SKU",170),("Tên sản phẩm",360),("Thời gian thêm",200),("Sửa lần cuối",200)])?;self.insert(SKU_GRID,Some(SKU),h,10,false);
        self.l(Some(EVEN),HISTORY_TITLE,"LỊCH SỬ IN TEM",19,true,false)?;
        self.l(Some(EVEN),HISTORY_DATE_L,"Ngày in",11,false,false)?;
        let h=n::date(self.hwnd,HISTORY_DATE)?;self.insert(HISTORY_DATE,Some(EVEN),h,11,false);
        self.b(Some(EVEN),HISTORY_FOLDER,"MỞ THƯ MỤC LƯU TRỮ")?;self.b(Some(EVEN),HISTORY_EXPORT,"XUẤT EXCEL LỊCH SỬ")?;
        self.l(Some(EVEN),HISTORY_STATE,"",10,false,false)?;
        let h=n::grid(self.hwnd,HISTORY_GRID,&[("STT",60),("Ngày",110),("Giờ in",100),("SO",250),("Số tem",80),("Tổng kiện",90),("Lượt",80),("Từ kiện",80),("Đến kiện",80)])?;self.insert(HISTORY_GRID,Some(EVEN),h,10,false);
        if !self.smoke{n::set_checked(self.h(AUTOSTART),auto_enabled());}
        Ok(())
    }
    fn rect(&self,id:u16,x:i32,y:i32,w:i32,h:i32){n::set_rect(self.h(id),x,y,w,h);}
    fn layout(&self){
        let (w,h)=n::window_size(self.hwnd);if w<10||h<10{return;}
        let s=|x|n::scale(self.hwnd,x);let pad=s(20);let gap=s(8);let body=w-2*pad;let bottom=h-s(27);
        n::active_nav(NAV+self.page);
        for (id,c) in &self.controls{
            let mut show=c.page.map_or(true,|p|p==self.page);
            if *id==NAV+WEB&&!self.web_visible{show=false;}
            if *id==REVIEW{show=self.page==EVEN&&ReviewMarker::new(&self.root).pending();}
            if matches!(*id,SETTINGS_NOTE|INFO_NOTE|HY_NOTE|CLIENT_NOTE){show=false;}
            if *id==HISTORY_STATE{show=self.page==EVEN&&!n::get_text(c.h).is_empty();}
            if *id==WEB_BUSY{show=self.page==WEB;}
            if WEB_PARENTS.contains(id){show=self.page==WEB&&*id==WEB_PARENTS[self.web_page as usize];n::enable(c.h,!workflow::browser_locked(self.manual_lock,self.busy));}
            if *id==WEB_DONE{show=self.page==WEB&&!self.busy&&self.web_page==Page::Correction;}
            if *id==WEB_STOP{show=self.page==WEB&&self.busy;}
            n::show(c.h,show);if show{n::font(c.h,c.pt,c.bold);}
        }
        let tabs:Vec<_>=PAGES.into_iter().filter(|p|*p!=WEB||self.web_visible).collect();
        for (i,p) in tabs.iter().enumerate(){let x=w*i as i32/tabs.len() as i32;let right=w*(i as i32+1)/tabs.len() as i32;self.rect(NAV+*p,x+1,s(2),right-x-2,s(48));n::invalidate(self.h(NAV+*p));}
        self.rect(FOOTER,pad,bottom,body,s(24));
        let top=s(65);
        let ready_w=s(265);
        self.rect(SO_LABEL,pad,s(63),s(92),s(48));
        self.rect(SO,pad+s(100),s(63),body-s(100)-ready_w-gap,s(48));
        self.rect(READY,w-pad-ready_w,s(63),ready_w,s(48));
        let review=ReviewMarker::new(&self.root).pending();
        let actions=if review{vec![STOP,SHOW,REVIEW,EXPORT_CORRECTION]}else{vec![STOP,SHOW,EXPORT_CORRECTION]};
        let bw=(body-gap*(actions.len() as i32-1))/actions.len() as i32;
        for (i,id) in actions.iter().enumerate(){let x=pad+i as i32*(bw+gap);self.rect(*id,x,s(121),if i+1==actions.len(){w-pad-x}else{bw},s(42));}
        self.rect(STATE,pad,s(173),body,s(50));
        self.rect(HISTORY_TITLE,pad,s(240),body,s(34));
        let toolbar_y=s(282);
        self.rect(HISTORY_DATE_L,pad,toolbar_y,s(68),s(36));
        self.rect(HISTORY_DATE,pad+s(76),toolbar_y,s(160),s(36));
        self.rect(HISTORY_EXPORT,w-pad-s(205),toolbar_y,s(205),s(36));
        self.rect(HISTORY_FOLDER,w-pad-s(205)-gap-s(232),toolbar_y,s(232),s(36));
        let history_error=!n::get_text(self.h(HISTORY_STATE)).is_empty();
        let grid_y=if history_error{s(352)}else{s(326)};
        self.rect(HISTORY_STATE,pad,s(322),body,s(26));
        self.rect(HISTORY_GRID,pad,grid_y,body,(bottom-grid_y-gap).max(1));
        if self.page==EVEN{
            n::grid_header_font(self.h(HISTORY_GRID));
            let inner=(body-s(20)).max(1);
            n::grid_widths(self.h(HISTORY_GRID),&[inner*5/100,inner*12/100,inner*10/100,inner*26/100,inner*9/100,inner*11/100,inner*9/100,inner*9/100,inner*9/100]);
        }
        let web_width=(w-7*gap)/6;
        for (i,id) in [WEB_PRINT,WEB_CORRECTION,WEB_SKU,WEB_HIDE,WEB_LOCK,WEB_STOP].iter().enumerate(){self.rect(*id,gap+i as i32*(web_width+gap),s(55),web_width,s(38));}
        let browser_y=if self.web_page==Page::Correction&&!self.busy{s(169)}else{s(124)};
        self.rect(WEB_DONE,gap,s(124),w-2*gap,s(40));self.rect(WEB_BUSY,pad,s(95),body,s(26));
        let web_status=if self.busy{format!("ĐANG KHÓA · {}",n::get_text(self.h(STATE)))}else if self.manual_lock{"TRÌNH DUYỆT ĐANG KHÓA · Chỉ quan sát".into()}else{"TRÌNH DUYỆT ĐANG MỞ KHÓA".into()};
        n::set_text(self.h(WEB_BUSY),&web_status);
        n::set_text(self.h(WEB_LOCK),if workflow::browser_locked(self.manual_lock,self.busy){"MỞ KHÓA TRÌNH DUYỆT"}else{"KHÓA TRÌNH DUYỆT"});
        n::enable(self.h(WEB_LOCK),!self.busy);
        for id in WEB_PARENTS{self.rect(id,0,browser_y,w,(bottom-browser_y).max(1));}
        self.rect(INFO_TITLE,pad,top,body,s(48));
        self.rect(AUTOSTART,pad,s(100),body/2-gap,s(36));self.rect(CLEAR_BROWSER,w-pad-s(285),s(100),s(285),s(36));
        self.rect(SETTINGS_NOTE,pad,s(142),body,s(26));self.rect(INFO_NOTE,pad,s(170),body,s(46));
        let section_width=(body-4*gap)/5;
        for i in 0..5{let x=pad+i*(section_width+gap);self.rect(INFO_FIRST+i as u16,x,s(120),if i==4{w-pad-x}else{section_width},s(44));n::invalidate(self.h(INFO_FIRST+i as u16));}
        self.rect(INFO_SECTION,pad,s(178),body,s(43));
        self.rect(INFO_BODY,pad,s(229),body,(bottom-s(229)-gap).max(1));
        self.rect(SETTINGS_TITLE,pad,top,body,s(30));
        self.rect(THEME_LABEL,pad,s(146),s(100),s(36));
        let theme_w=s(180);for (i,id) in [THEME_AUTO,THEME_LIGHT,THEME_DARK].iter().enumerate(){self.rect(*id,pad+s(108)+i as i32*(theme_w+gap),s(146),theme_w,s(36));}
        self.rect(ACCOUNTS_TITLE,pad,s(202),body,s(32));
        for (right,title,user_l,user,pass_l,pass,note,state,extra) in [
            (false,HY_TITLE,HY_USER_L,HY_USER,HY_PASS_L,HY_PASS,HY_NOTE,HY_STATE,HY_SESSION),
            (true,CLIENT_TITLE,CLIENT_USER_L,CLIENT_USER,CLIENT_PASS_L,CLIENT_PASS,CLIENT_NOTE,CLIENT_STATE,CLIENT_ACTIVATION)]{
            let x=pad+if right{body/2+gap}else{0};let col=body/2-gap;
            let lw=s(148);let fw=(col-lw-gap).max(1);
            self.rect(title,x,s(240),col,s(32));
            self.rect(user_l,x,s(282),lw,s(36));self.rect(user,x+lw+gap,s(282),fw,s(36));
            self.rect(pass_l,x,s(326),lw,s(36));self.rect(pass,x+lw+gap,s(326),fw,s(36));
            self.rect(note,x,s(438),col,s(29));self.rect(extra,x,s(370),col,s(30));
            let buttons=if right{[CLIENT_SAVE,CLIENT_CLEAR]}else{[HY_SAVE,HY_CLEAR]};let ww=(col-gap)/2;
            self.rect(buttons[0],x,s(408),ww,s(36));self.rect(buttons[1],x+ww+gap,s(408),ww,s(36));
            if right{self.rect(ACTIVATE,x,s(452),col,s(36));}else{self.rect(HY_LOGIN,x,s(452),ww,s(36));self.rect(HY_LOGOUT,x+ww+gap,s(452),ww,s(36));}
            self.rect(state,x,s(492),col,s(28));
        }
        self.rect(PROFILE_STATE,pad,s(522),body,s(26));self.rect(STORAGE,pad,s(558),body,s(42));
        self.rect(SKU_TITLE,pad,top,body-s(370),s(52));
        let sw=s(118);
        for (i,id) in [SKU_ADD,SKU_EDIT,SKU_DELETE].iter().enumerate(){self.rect(*id,w-pad-3*sw-2*gap+i as i32*(sw+gap),s(73),sw,s(43));}
        self.rect(SKU_STATE,pad,s(134),body,s(42));self.rect(SKU_GRID,pad,s(180),body,(bottom-s(180)-gap).max(1));
        if self.page==SKU{n::grid_header_font(self.h(SKU_GRID));n::grid_widths(self.h(SKU_GRID),&[body*7/100,body*17/100,body*36/100,body*20/100,body*20/100-4]);}
        if let Some(v)=self.views.as_ref(){let _=v.resize();}
        if let Some(v)=&self.display{let _=v.select(if self.page==WEB{Some(self.web_page)}else{None});let _=v.resize();}
    }
    fn status(&self,s:&str){n::set_text(self.h(STATE),s);if self.busy{n::set_text(self.h(WEB_BUSY),&format!("ĐANG KHÓA · {s}"));}}
    // Readiness is independent of tab layout. Refresh it whenever the underlying
    // state changes, even if the user is already on the even-print page.
    fn apply_print_controls(&self,ready:bool,review:bool){
        let input_ready=ready&&!review&&!self.busy&&self.startup.is_none();
        n::enable(self.h(SO),input_ready);
        n::enable(self.h(READY),!ready&&!review&&!self.busy&&self.views.is_some());
        n::set_text(self.h(READY),if ready{"SUPRA ĐÃ SẴN SÀNG"}else{"SUPRA SẴN SÀNG"});
    }
    fn sync_print_controls(&self){
        let ready=self.ready.is_some()&&self.views.as_ref().is_some_and(|v|!v.failed()&&Some(v.generation())==self.ready);
        self.apply_print_controls(ready,ReviewMarker::new(&self.root).pending());
    }
    fn controls_state(&self){
        let review=ReviewMarker::new(&self.root).pending();
        for (id,c) in &self.controls{
            if nav_page(*id).is_some()||matches!(*id,SHOW|EXPORT_CORRECTION|REVIEW|WEB_HIDE|WEB_PRINT|WEB_CORRECTION|WEB_SKU|WEB_DONE|AUTOSTART|CLEAR_BROWSER|HY_SAVE|HY_CLEAR|HY_LOGIN|HY_LOGOUT|CLIENT_SAVE|CLIENT_CLEAR|ACTIVATE|SKU_ADD|SKU_EDIT|SKU_DELETE|HISTORY_FOLDER|HISTORY_EXPORT|HISTORY_DATE|HY_USER|HY_PASS|CLIENT_USER|CLIENT_PASS){
                n::enable(c.h,*id!=HISTORY_EXPORT||n::get_text(self.h(HISTORY_STATE)).is_empty());
            }
        }
        self.sync_print_controls();
        n::set_text(self.h(SHOW),if self.web_visible{"ẨN TRÌNH DUYỆT"}else{"HIỆN TRÌNH DUYỆT"});
        n::enable(self.h(REVIEW),review);
        n::enable(self.h(STOP),true);n::enable(self.h(WEB_STOP),self.busy);
        if self.startup.is_some(){for id in [HY_SAVE,HY_CLEAR,HY_LOGIN,HY_LOGOUT,CLIENT_SAVE,CLIENT_CLEAR,ACTIVATE]{n::enable(self.h(id),false);}}
        n::enable(self.h(STORAGE),!self.busy&&self.startup.is_none());
        self.account_inputs_state();
        self.layout();
    }
    fn set_busy(&mut self,on:bool,c:Option<Arc<AtomicBool>>){
        self.busy=on;n::busy(on,c);
        if on{
            let state=Rc::new(Cell::new((self.page,self.web_visible,self.web_page)));self.aux_state=Some(state.clone());
            let mut aux=Self{hwnd:self.hwnd,controls:self.controls.clone(),page:self.page,web_visible:self.web_visible,web_page:self.web_page,root:self.root.clone(),views:None,ready:None,busy:true,watch:self.watch.clone(),startup:None,redirects:0,last_redirect:Instant::now(),printer_stage:0,printer_started:None,smoke:self.smoke,restart:false,aux_state:None,manual_lock:self.manual_lock,display:self.views.as_ref().map(|v|v.display())};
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
            self.refresh_watch();self.refresh_history();
        }
        self.controls_state();
    }
    fn select_info(&self,id:u16)->bool{
        let Some(index)=id.checked_sub(INFO_FIRST).filter(|i|(*i as usize)<INFO_SECTIONS.len())else{return false;};
        let (_,title,body)=INFO_SECTIONS[index as usize];n::active_info(id);n::set_text(self.h(INFO_SECTION),title);n::set_text(self.h(INFO_BODY),body);n::document_start(self.h(INFO_BODY));
        for i in 0..5{n::invalidate(self.h(INFO_FIRST+i));}true
    }
    fn aux_command(&mut self,id:u16)->Result<()>{
        if self.select_info(id){return Ok(());}
        if let Some(page)=nav_page(id){if self.page!=page{self.page=page;if self.page==WEB{self.web_visible=true;}self.layout();}return Ok(());}
        match id{
            0=>{self.layout();Ok(())},
            SHOW|WEB_HIDE=>{self.web_visible=!self.web_visible;self.page=if self.web_visible{WEB}else{EVEN};self.layout();Ok(())},
            WEB_PRINT|WEB_CORRECTION|WEB_SKU=>{self.web_page=match id{WEB_PRINT=>Page::Print,WEB_CORRECTION=>Page::Correction,_=>Page::Sku};self.page=WEB;self.web_visible=true;self.layout();Ok(())},
            SKU_ADD|SKU_EDIT|SKU_DELETE|HISTORY_DATE|HISTORY_FOLDER|HISTORY_EXPORT|EXPORT_CORRECTION|AUTOSTART=>self.command(id),
            _=>{n::toast(self.hwnd,"Nghiệp vụ đang chạy. Thao tác này dùng chung WMS hoặc phiên HY1; hãy thực hiện sau khi hoàn tất.");Ok(())}
        }
    }
    fn activate_tab(&mut self,page:u16)->Result<()>{
        if page==WEB{self.web_visible=true;}
        self.page=page;n::set_text(self.h(SHOW),if self.web_visible{"ẨN TRÌNH DUYỆT"}else{"HIỆN TRÌNH DUYỆT"});self.layout();
        if let Some(v)=self.views.as_mut(){v.show(if page==WEB{Some(self.web_page)}else{None})?;if page!=WEB{v.set_idle();}}
        if page==EVEN{n::focus(self.h(SO));}
        if page!=WEB{unsafe{SetTimer(Some(self.hwnd),2,60_000,None);}}else{unsafe{let _=KillTimer(Some(self.hwnd),2);}}
        Ok(())
    }
    fn reveal(&mut self)->Result<()>{self.web_page=Page::Print;self.activate_tab(WEB)}
    fn hide_browser(&mut self)->Result<()>{self.web_visible=false;self.activate_tab(EVEN)}
    fn start_browser(&mut self)->Result<()>{
        self.status("ĐANG KHỞI TẠO TRÌNH DUYỆT WMS");
        let cancel=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(cancel));
        let parents=WEB_PARENTS.map(|id|self.h(id));
        let result=Views::new(&self.root,parents);
        self.set_busy(false,None);
        self.views=Some(result?);self.ready=None;self.printer_stage=0;self.printer_started=None;
        self.reveal()?;self.sync_print_controls();self.status("Đăng nhập WMS · Tự mở bảng chọn máy in, sau đó xác nhận SUPRA SẴN SÀNG.");
        unsafe{SetTimer(Some(self.hwnd),1,1100,None);}
        Ok(())
    }
    fn startup_session(&mut self){
        let root=self.root.clone();let hwnd=self.hwnd.0 as usize;
        let(tx,rx)=mpsc::channel();
        self.startup=Some(rx);self.controls_state();
        thread::spawn(move||{
            let result=Gather::new(root).and_then(|g|g.startup(&AtomicBool::new(false)).map(|_|())).map_err(|e|e.to_string());
            let _=tx.send(result);
            unsafe{let _=PostMessageW(Some(HWND(hwnd as *mut std::ffi::c_void)),WM_APP,WPARAM(0),LPARAM(0));}
        });
    }
    fn check_startup(&mut self){
        let result=match self.startup.as_ref().map(|r|r.try_recv()){Some(Ok(r))=>Some(r),Some(Err(mpsc::TryRecvError::Disconnected))=>Some(Err("Không hoàn tất khởi tạo phiên tập kết.".into())),_=>None};
        if let Some(result)=result{
            self.startup=None;self.refresh_accounts();self.controls_state();
            if self.ready.is_some()&&!self.busy&&!ReviewMarker::new(&self.root).pending(){
                self.status("SUPRA SẴN SÀNG · Đã xác nhận thủ công · Nhập SO và Enter");
                if self.page==EVEN{n::focus(self.h(SO));}
            }
            if let Err(e)=result{n::warn(self.hwnd,"Tài khoản tập kết",&e);}
        }
    }
    fn tick(&mut self,id:usize){
        self.check_startup();
        if id==4&&!self.busy&&n::theme_mode()==THEME_AUTO{
            let hour=Local::now().hour();if n::dark()!=(hour<6||hour>=18){n::set_theme(self.hwnd,THEME_AUTO,hour);}
        }
        if id==2{unsafe{let _=KillTimer(Some(self.hwnd),2);}if !self.busy&&self.page!=WEB{if let Some(v)=&self.views{v.sleep_all();}}}
        if id==1&&!self.busy&&self.ready.is_none(){
            if let Some(v)=self.views.as_mut(){
                if let Ok(p)=v.printer_view(){
                    if let Ok(source)=p.source(){
                        if source.starts_with("https://wms-supra.winmart.vn/sft3/app/")&&!source.to_ascii_lowercase().contains("/login"){
                            let authenticated=p.eval("document.querySelectorAll('mat-toolbar#app-header app-header > button.mat-menu-trigger.m-r-5').length===1").ok()==Some(serde_json::Value::Bool(true));
                            if authenticated{
                                if source.trim_end_matches('/')==browser::LIST{
                                    let started=self.printer_started.get_or_insert_with(Instant::now);
                                    match printer::open_setup_step(p,&mut self.printer_stage){
                                        Ok(true)=>{unsafe{let _=KillTimer(Some(self.hwnd),1);}self.status("Chọn máy in trên WMS, sau đó xác nhận SUPRA SẴN SÀNG.");}
                                        Ok(false) if started.elapsed()<Duration::from_secs(30)=>{},
                                        _=>{unsafe{let _=KillTimer(Some(self.hwnd),1);}n::warn(self.hwnd,"Thiết lập máy in","Không tự mở được bảng chọn máy in. Vui lòng mở Thiết lập máy in trực tiếp trên WMS.");}
                                    }
                                }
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
                self.redirects=0;self.printer_stage=0;self.printer_started=None;unsafe{SetTimer(Some(self.hwnd),1,1100,None);}self.controls_state();
            }
        }
    }
    fn manual_ready(&mut self)->Result<()>{
        let v=self.views.as_ref().ok_or_else(||"Trình duyệt WMS chưa khởi tạo. Hãy mở WMS trước.".to_string())?;
        if !v.authenticated()||v.failed(){return Err("Chưa đăng nhập WMS. Hãy kiểm tra trình duyệt trước.".into());}
        if !n::ask(self.hwnd,"SUPRA SẴN SÀNG · Xác nhận thủ công","Xác nhận anh đã đăng nhập WMS và tự kiểm tra/thiết lập máy in phù hợp.\n\nPhần mềm chỉ tự mở bảng chọn máy in; người dùng tự chọn và xác nhận. Lệnh in sẽ chỉ được gửi sau khi WMS vượt qua kiểm tra trạng thái đơn, phạm vi kiện và nút in.\n\nPhần mềm không xác nhận máy in vật lý đã hoạt động. Tiếp tục?"){return Ok(());}
        self.ready=Some(v.generation());unsafe{let _=KillTimer(Some(self.hwnd),1);}
        self.sync_print_controls();
        self.status(if self.startup.is_some(){"SUPRA ĐÃ XÁC NHẬN · Đang kiểm tra phiên HY1; ô SO sẽ tự mở khi hoàn tất."}else{"SUPRA SẴN SÀNG · Đã xác nhận thủ công · Nhập SO và Enter"});
        self.web_visible=true;self.activate_tab(EVEN)?;
        if self.startup.is_none(){n::focus(self.h(SO));}
        Ok(())
    }
    fn print(&mut self)->Result<()>{
        if self.busy||self.startup.is_some(){return Ok(());}
        let generation=self.ready.ok_or_else(||"Chưa xác nhận SUPRA SẴN SÀNG hoặc máy in WMS. Không thể in tem.".to_string())?;
        let so=n::get_text(self.h(SO)).trim().to_uppercase();
        if !workflow::valid_so(&so){return Err("Mã SO không hợp lệ (5–50 ký tự A-Z, số, _ hoặc -).".into());}
        if self.views.is_none(){return Err("Web WMS chưa sẵn sàng.".into());}
        let c=Arc::new(AtomicBool::new(false));self.set_busy(true,Some(c.clone()));
        let mut views=self.views.take().ok_or_else(||"Web WMS chưa sẵn sàng.".to_string())?;
        let mut ui=NativeOperator{owner:self.hwnd,status:self.h(STATE),web_status:self.h(WEB_BUSY)};
        let result=engine::run(&mut views,&so,generation,c.clone(),&mut ui);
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
        self.set_busy(false,None);result?;self.reveal()?;self.redirects=0;self.printer_stage=0;self.printer_started=None;unsafe{SetTimer(Some(self.hwnd),1,1100,None);}
        n::info(self.hwnd,"Đã xóa dữ liệu trình duyệt","Đã xóa dữ liệu duyệt web của ứng dụng. Hãy đăng nhập WMS để thiết lập lại.");Ok(())
    }
    fn account_inputs_state(&self){
        let sessions=Sessions::new(self.root.clone());
        let locked=sessions.activated()&&sessions.load().ok().is_some_and(|s|!s.paused&&s.token.is_some()&&sessions.verify_binding(&s).is_ok());
        let editable=!locked&&!self.busy&&self.startup.is_none();
        for id in [HY_USER,HY_PASS,CLIENT_USER,CLIENT_PASS,HY_SAVE,CLIENT_SAVE,ACTIVATE]{n::enable(self.h(id),editable);}
    }
    fn refresh_accounts(&self){
        n::set_text(self.h(PROFILE_STATE),if Profile::embedded().is_ok(){"Cấu hình HY1: Đã tích hợp"}else{"Bản kiểm thử · Chưa tích hợp cấu hình HY1"});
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
        self.account_inputs_state();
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
        let result=engine::gather_worker(self.root.clone(),if login{engine::GatherOperation::Login}else{engine::GatherOperation::Logout},c);
        self.set_busy(false,None);self.refresh_accounts();result?;
        n::info(self.hwnd,"Tài khoản tập kết",if login{"Đăng nhập và kiểm tra truy cập HY1 thành công."}else{"Đã đăng xuất phiên tập kết HY1."});Ok(())
    }
    fn refresh_watch(&mut self){
        match store::read_watch(&self.root){
            Ok(rows)=>{
                let data=rows.iter().enumerate().map(|(i,r)|vec![(i+1).to_string(),r.sku.clone(),r.product_name.clone(),display_dt(&r.added_at),display_dt(&r.updated_at)]).collect::<Vec<_>>();
                n::grid_rows(self.h(SKU_GRID),&data);n::set_text(self.h(SKU_STATE),&format!("{} SKU",rows.len()));self.watch=rows;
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
                let data=rows.iter().enumerate().map(|(i,r)|{let dt=store::timestamp(&r.confirmed_at).ok();vec![(i+1).to_string(),dt.map(|t|t.format("%d/%m/%Y").to_string()).unwrap_or_default(),dt.map(|t|t.format("%H:%M:%S").to_string()).unwrap_or_default(),r.so.clone(),r.cartons.to_string(),r.batch.as_ref().map(|b|b.total.to_string()).unwrap_or_default(),r.batch_label(),r.batch.as_ref().map(|b|b.begin.to_string()).unwrap_or_default(),r.batch.as_ref().map(|b|b.finish.to_string()).unwrap_or_default()]}).collect::<Vec<_>>();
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
    fn manage_storage(&mut self)->Result<()>{
        if self.busy||self.startup.is_some(){return Err("Đang xử lý nghiệp vụ hoặc phiên HY1. Hãy hoàn tất trước.".into());}
        let chosen=storage_dialog(self.hwnd,&self.root,false)?;
        let Some(target)=chosen else{return Ok(());};
        if ReviewMarker::new(&self.root).pending(){return Err("Cần đối chiếu lượt nghiệp vụ chưa xác minh trước khi chuyển dữ liệu.".into());}
        let loc=storage::location().map_err(|e|e.to_string())?;
        let target=storage::validate_target(&self.root,&target,&loc).map_err(|e|e.to_string())?;
        if !n::ask(self.hwnd,"Di chuyển dữ liệu",&format!("Thư mục đích:\n{}\n\nPhần mềm sẽ đóng WMS, sao chép và xác minh dữ liệu, rồi tự khởi động lại. Thư mục nguồn được giữ làm dự phòng; không xóa hoặc hợp nhất dữ liệu. Phiên WMS có thể cần đăng nhập lại. Chỉ thực hiện khi các bản EXE khác đã đóng. Tiếp tục?",target.display())){return Ok(());}
        let process=if let Some(v)=&self.views{Some(storage::BrowserProcess::open(v.browser_process_id()?).map_err(safe)?)}else{None};
        // Modal owner is disabled while WebView closes and the worker copies.
        let mut progress=n::Modal::new(self.hwnd,"Di chuyển dữ liệu",650,180)?;
        progress.label("Đang đóng WebView2 và xác minh dữ liệu...",930,14,true,true,15,15,600,56)?;
        progress.label("Không tắt máy hoặc chạy phiên bản khác trong lúc di chuyển.",931,10,false,true,15,77,600,40)?;
        n::show(progress.hwnd,true);self.ready=None;
        unsafe{let _=KillTimer(Some(self.hwnd),1);let _=KillTimer(Some(self.hwnd),2);}
        self.views.take();
        let result=(||{
            if let Some(process)=process{
                let deadline=Instant::now()+Duration::from_secs(25);
                loop{if process.exited().map_err(safe)?{break;}
                    if Instant::now()>=deadline{return Err("WebView2 chưa đóng hoàn toàn. Không di chuyển dữ liệu để tránh hỏng hồ sơ trình duyệt.".into());}
                    browser::pump()?;thread::sleep(Duration::from_millis(80));
                }
            }
            let source=self.root.clone();let config=storage::config_path().map_err(safe)?;
            storage_worker(move||{storage::low_priority();storage::relocate(&source,&target,&loc,&config).map(|_|()).map_err(|e|format!("Không di chuyển được dữ liệu: {e}. Dữ liệu nguồn vẫn giữ nguyên."))})
        })();
        drop(progress);n::discard_commands();
        match result{
            Ok(())=>{self.restart=true;Ok(())}
            Err(e)=>{let _=self.start_browser();Err(e)}
        }
    }
    fn command(&mut self,id:u16)->Result<()>{
        if self.select_info(id){return Ok(());}
        if let Some(page)=nav_page(id){if self.page==page{return Ok(());}return self.activate_tab(page);}
        match id{
            SO=>self.print(),SHOW=>if self.web_visible{self.hide_browser()}else{self.reveal()},READY=>self.manual_ready(),STOP=>{n::toast(self.hwnd,"Không có lượt in tem tự động đang chạy.");Ok(())},
            REVIEW=>self.review(),EXPORT_CORRECTION=>self.export_correction(),
            WEB_HIDE=>self.hide_browser(),
            WEB_LOCK=>{let locked=!self.manual_lock;let mut f=tempfile::NamedTempFile::new_in(&self.root).map_err(safe)?;use std::io::Write;f.write_all(if locked{b"1"}else{b"0"}).map_err(safe)?;f.as_file().sync_all().map_err(safe)?;f.persist(self.root.join("browser-lock.txt")).map_err(|e|safe(e.error))?;self.manual_lock=locked;self.controls_state();Ok(())},
            WEB_PRINT|WEB_CORRECTION|WEB_SKU=>{
                self.web_page=match id{WEB_PRINT=>Page::Print,WEB_CORRECTION=>Page::Correction,_=>Page::Sku};
                self.activate_tab(WEB)
            }
            WEB_DONE=>{self.hide_browser()?;self.status("Đã sửa xong trên WMS. Quét lại SO để kiểm tra số kiện và SKU.");Ok(())}
            THEME_AUTO|THEME_LIGHT|THEME_DARK=>{fs::write(self.root.join("ui-theme.txt"),id.to_string()).map_err(safe)?;n::set_theme(self.hwnd,id,Local::now().hour());Ok(())}
            AUTOSTART=>{let enabled=n::checked(self.h(AUTOSTART));if let Err(e)=set_auto(enabled){n::set_checked(self.h(AUTOSTART),auto_enabled());return Err(e);}Ok(())}
            STORAGE=>self.manage_storage(),
            CLEAR_BROWSER=>self.reset_browser(),HY_SAVE=>self.save_account(Slot::Hy1),HY_CLEAR=>self.clear_account(Slot::Hy1),CLIENT_SAVE=>self.save_account(Slot::Client),CLIENT_CLEAR=>self.clear_account(Slot::Client),
            HY_LOGIN=>self.session_action(true),HY_LOGOUT=>self.session_action(false),ACTIVATE=>self.activation(),
            SKU_ADD|SKU_EDIT|SKU_DELETE=>self.sku_change(id),
            HISTORY_DATE=>{self.refresh_history();self.layout();Ok(())}
            HISTORY_FOLDER=>{let folder=self.root.join("PrintHistory");fs::create_dir_all(&folder).map_err(safe)?;std::process::Command::new("explorer.exe").arg(folder).spawn().map_err(safe)?;Ok(())}
            HISTORY_EXPORT=>self.export_history(),_=>Ok(())
        }
    }
}
fn storage_dialog(owner:HWND,root:&Path,smoke:bool)->Result<Option<PathBuf>>{
    let mut d=n::Modal::new(owner,"QUẢN LÝ DỮ LIỆU LƯU TRỮ",880,675)?;
    d.label("QUẢN LÝ DỮ LIỆU LƯU TRỮ",930,20,true,false,18,10,824,38)?;
    d.label("Thư mục hiện tại",931,11,true,false,18,54,824,25)?;
    let path=n::edit(d.hwnd,&root.display().to_string(),939,11,ES_READONLY as u32,0)?;d.place(path,18,82,824,36);
    let free=storage::free(root).map(storage::size_text).unwrap_or_else(|_|"Không xác định".into());
    d.label(&format!("Dung lượng trống: {free} · Chỉ tính kích thước file, không tính phần cấp phát ổ đĩa"),940,10,false,false,18,124,824,27)?;
    let total=d.label("",941,13,true,false,18,157,824,32)?;
    let when=d.label("",942,10,false,false,18,192,824,28)?;
    let grid=n::grid(d.hwnd,938,&[("Nhóm dữ liệu",420),("Dung lượng",190),("Số file",180)])?;d.place(grid,18,226,824,256);
    let open=d.button("MỞ THƯ MỤC",950,18,494,196,43)?;
    let calc=d.button("TÍNH DUNG LƯỢNG",951,224,494,196,43)?;
    let migrate=d.button("DI CHUYỂN DỮ LIỆU",952,430,494,196,43)?;
    let reset=d.button("VỀ MẶC ĐỊNH",953,636,494,206,43)?;
    let close=d.button("ĐÓNG",n::EXIT,636,548,206,42)?;
    d.label("Chọn một dòng để mở nhóm dữ liệu tương ứng. Không chọn dòng sẽ mở thư mục gốc.",943,10,false,false,18,543,605,47)?;
    let mut snap=storage::cached(root);
    let refresh=|snap:Option<&storage::Snapshot>|{
        let rows=storage::GROUPS.iter().enumerate().map(|(i,name)|vec![name.to_string(),snap.map(|s|storage::size_text(s.groups[i].bytes)).unwrap_or_else(||"—".into()),snap.map(|s|s.groups[i].files.to_string()).unwrap_or_else(||"—".into())]).collect::<Vec<_>>();
        n::grid_rows(grid,&rows);
        n::set_text(total,&snap.map(|s|format!("Tổng dung lượng: {} · {} file",storage::size_text(s.total().bytes),s.total().files)).unwrap_or_else(||"Tổng dung lượng: Chưa tính".into()));
        n::set_text(when,&snap.map(|s|format!("Lần tính: {}{}",s.checked_at,if s.skipped>0{format!(" · Chưa đọc được {} mục; kết quả chưa đầy đủ",s.skipped)}else{String::new()})).unwrap_or_else(||"Bấm Tính dung lượng để quét một lần.".into()));
    };
    refresh(snap.as_ref());
    if smoke{if n::grid_count(grid)!=storage::GROUPS.len()||!n::grid_palette_matches(grid){return Err("UI_SMOKE_STORAGE_GRID".into());}return Ok(None);}
    loop{
        match d.wait(n::EXIT,None,None){
            950=>{
                let item=n::grid_selected(grid).and_then(|i|storage::ITEMS.get(i)).copied().unwrap_or("");
                let p=root.join(item);
                let mut explorer=std::process::Command::new("explorer.exe");
                if p.is_file(){explorer.arg(format!("/select,{}",p.display()));}else{explorer.arg(if p.is_dir(){p}else{root.to_path_buf()});}
                if explorer.spawn().is_err(){n::warn(d.hwnd,"Mở thư mục","Không mở được thư mục.");}
            }
            951=>{
                for h in [open,calc,migrate,reset,close]{n::enable(h,false);}n::set_text(total,"Đang tính dung lượng...");
                let p=root.to_path_buf();
                let result=worker(move||{storage::low_priority();let s=storage::scan(&p).map_err(safe)?;let _=storage::save_cache(&s);Ok(s)});
                for h in [open,calc,migrate,reset,close]{n::enable(h,true);}
                match result{Ok(v)=>{snap=Some(v);refresh(snap.as_ref());}Err(e)=>{refresh(snap.as_ref());n::warn(d.hwnd,"Tính dung lượng",&e);}}
            }
            952=>{
                let Some(parent)=n::pick_folder(d.hwnd) else{continue;};
                return Ok(Some(parent.join("SupraAutoPackLe")));
            }
            953=>{let p=storage::default_root().map_err(safe)?;if p==root{n::info(d.hwnd,"Vị trí mặc định","Dữ liệu đang ở vị trí mặc định.");}else{return Ok(Some(p));}}
            _=>return Ok(None)
        }
    }
}
fn storage_worker<T:Send+'static>(f:impl FnOnce()->Result<T>+Send+'static)->Result<T>{
    let (tx,rx)=mpsc::channel();let task=thread::spawn(move||{let _=tx.send(f());});
    let result=loop{
        match rx.try_recv(){Ok(r)=>break r,Err(mpsc::TryRecvError::Disconnected)=>break Err("Không hoàn thành tác vụ lưu trữ.".into()),Err(mpsc::TryRecvError::Empty)=>{}}
        // Never abandon an in-progress copy even if a quit message arrives.
        let _=browser::pump();thread::sleep(Duration::from_millis(40));
    };
    let _=task.join();result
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
struct NativeOperator{owner:HWND,status:HWND,web_status:HWND}
impl NativeOperator{fn update(&self,s:&str){n::set_text(self.status,s);n::set_text(self.web_status,&format!("ĐANG KHÓA · {s}"));}}
impl engine::Operator for NativeOperator{
    fn verify_print(&mut self,message:&str)->bool{n::ask(self.owner,"Xác minh lượt in",message)}
    fn status(&mut self,s:&str){self.update(s);}
    fn confirm(&mut self,data:&Confirmation)->Decision{
        match confirmation_dialog(self.owner,data){Ok(d)=>d,Err(e)=>{n::warn(self.owner,"Đối chiếu số kiện",&e);Decision::Exit}}
    }
    fn correction(&mut self,current:&str,all_skus:&[engine::Match])->CorrectionDecision{
        match correction_dialog(self.owner,current,all_skus){Ok(d)=>d,Err(e)=>{n::warn(self.owner,"Sửa số kiện",&e);CorrectionDecision::Exit}}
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
    let alert=!data.can_print||!data.matches.is_empty();
    let rows_visible=data.matches.len().min(8) as i32;
    let grid_height=if rows_visible==0{0}else{rows_visible*27+4};
    let grid_top=242;let button_y=if rows_visible==0{214}else{grid_top+grid_height+14};
    let mut d=n::Modal::new(owner,"IN TEM CHẴN · ĐỐI CHIẾU SỐ KIỆN",990,button_y+112)?;
    d.label(&data.heading,if alert{915}else{913},24,true,true,18,12,944,58)?;
    d.label(&data.count,if alert{911}else{910},52,true,true,18,70,944,104)?;
    let warning=if !data.matches.is_empty(){format!("CẢNH BÁO · {} SKU CẦN KIỂM TRA · BẮT BUỘC ĐỐI CHIẾU HÀNG",data.matches.len())}
        else if data.can_print{"KHÔNG CÓ SKU CẦN CẢNH BÁO".into()}else{"SỐ KIỆN / PHẠM VI KHÔNG HỢP LỆ · KHÔNG THỂ IN".into()};
    d.label(&warning,if alert{912}else{913},15,true,true,18,174,944,36)?;
    if rows_visible>0{
        let cols=[("SKU",168),("Tên sản phẩm",410),("PCB",82),("SL Đặt",115),("Base Unit",139)];
        let mut x=18;
        for (i,(name,width)) in cols.iter().enumerate(){d.label(name,916+i as u16,12,true,i!=1,x,210,*width,32)?;x+=*width;}
        d.label("",921,12,true,false,x,210,962-x,32)?;
        let grid=n::grid(d.hwnd,932,&cols)?;n::warning_grid(grid);d.place(grid,18,grid_top,944,grid_height);
        let rows=data.matches.iter().map(|m|vec![m.sku.clone(),m.product_name.clone(),m.pcb.clone(),m.ordered_quantity.clone(),m.base_unit.clone()]).collect::<Vec<_>>();
        n::grid_rows(grid,&rows);
        if n::grid_count(grid)!=data.matches.len(){return Err("Không hiển thị đầy đủ SKU cảnh báo. Chưa gửi lệnh in.".into());}
    }
    if data.can_print{
        d.button("OK · IN TEM",n::OK,18,button_y,302,62)?;d.button("SỬA SỐ KIỆN",n::BACK,331,button_y,302,62)?;d.button("THOÁT",n::EXIT,644,button_y,318,62)?;
    }else{d.button("SỬA SỐ KIỆN",n::BACK,18,button_y,460,62)?;d.button("THOÁT",n::EXIT,491,button_y,471,62)?;}
    Ok(match d.wait(if data.can_print&&data.matches.is_empty(){n::OK}else{n::EXIT},None,None){n::OK if data.can_print=>Decision::Print,n::BACK=>Decision::Correct,_=>Decision::Exit})
}
fn correction_dialog(owner:HWND,current:&str,all_skus:&[engine::Match])->Result<CorrectionDecision>{
    if all_skus.is_empty(){return Err("Chưa có danh sách SKU đầy đủ của đơn. Quét lại SO trước khi sửa kiện.".into());}
    let mut d=n::Modal::new(owner,"IN TEM CHẴN · SỬA SỐ KIỆN",990,650)?;
    d.label("SỬA SỐ KIỆN",930,20,true,true,18,12,944,40)?;
    d.label(&format!("Số kiện WMS hiện tại: {current}"),931,13,true,false,18,56,460,44)?;
    d.label("Số kiện đúng",934,13,true,false,500,56,135,44)?;
    let qty=n::edit(d.hwnd,"",933,22,ES_CENTER as u32|ES_NUMBER as u32,7)?;d.place(qty,640,56,322,44);
    d.label("TÍCH CHỌN SKU ẢNH HƯỞNG ĐẾN VIỆC SỬA KIỆN",1060,13,true,false,18,112,944,36)?;
    let grid=n::grid(d.hwnd,937,&[("SKU",175),("Tên sản phẩm",390),("PCB",92),("SL Đặt",125),("Base Unit",130)])?;
    n::grid_checkboxes(grid);
    d.place(grid,18,156,944,252);
    let rows=all_skus.iter().map(|m|vec![m.sku.clone(),m.product_name.clone(),m.pcb.clone(),m.ordered_quantity.clone(),m.base_unit.clone()]).collect::<Vec<_>>();
    n::grid_rows(grid,&rows);
    if n::grid_count(grid)!=all_skus.len(){return Err("Không hiển thị được đầy đủ SKU. Dừng sửa kiện để tránh chọn thiếu.".into());}
    let other=n::checkbox(d.hwnd,"Lý do khác",n::CORRECTION_OTHER)?;d.place(other,18,416,944,34);
    let reason=n::edit(d.hwnd,"",n::CORRECTION_REASON,11,ES_MULTILINE as u32|ES_AUTOVSCROLL as u32|ES_WANTRETURN as u32,300)?;
    d.place(reason,18,454,944,64);n::enable(reason,false);n::show(reason,false);
    d.button("XÁC NHẬN SỬA",n::OK,18,532,302,62)?;d.button("QUAY LẠI",n::BACK,331,532,302,62)?;d.button("THOÁT",n::EXIT,644,532,318,62)?;
    let mut focus=qty;
    loop{
        match d.wait_cancel(n::OK,n::BACK,Some(reason),Some(focus)){
            n::BACK=>return Ok(CorrectionDecision::Back),n::EXIT=>return Ok(CorrectionDecision::Exit),
            _=>{
                let value=n::get_text(qty).trim().parse::<u32>().ok().filter(|q|(1..=999999).contains(q));
                let Some(q)=value else{n::warn(d.hwnd,"Số kiện không hợp lệ","Số kiện phải là số nguyên dương từ 1 đến 999999.");focus=qty;continue;};
                let chosen=n::grid_checked(grid);
                let skus=chosen.into_iter().filter_map(|index|all_skus.get(index).map(|m|m.sku.clone())).collect::<Vec<_>>();
                let other_text=n::get_text(reason);
                let use_other=n::checked(other);
                let selection=workflow::CorrectionReason::new(skus,if use_other{Some(other_text.as_str())}else{None});
                if !selection.valid(q){
                    if use_other{n::warn(d.hwnd,"Lý do khác","Nhập lý do từ 3 đến 300 ký tự.");focus=reason;}
                    else{n::warn(d.hwnd,"Chưa chọn SKU","Tích ít nhất một SKU ảnh hưởng hoặc chọn Lý do khác.");focus=grid;}
                    continue;
                }
                return Ok(CorrectionDecision::Submit(q,selection));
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
    if std::env::args().any(|a|a=="--profile-smoke"){return Profile::embedded().map(|_|()).map_err(|e|e.to_string());}
    let web_smoke=std::env::args().any(|a|a=="--webview-smoke");
    let preview=std::env::args().find_map(|a|a.strip_prefix("--ui-preview=").map(str::to_owned));
    let smoke=preview.is_some()||web_smoke||std::env::args().any(|a|a=="--ui-smoke");
    unsafe{CoInitializeEx(None,COINIT_APARTMENTTHREADED).ok().map_err(|_|"Không khởi tạo được COM của Windows.".to_string())?;}
    let result=(||{
        n::initialize()?;
        let temp=if smoke{Some(tempfile::tempdir().map_err(safe)?)}else{None};
        let _global=if smoke{None}else{
            let path=storage::global_lock_path().map_err(safe)?;
            match fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).share_mode(0).open(path){
                Ok(lock)=>Some(lock),Err(e) if matches!(e.raw_os_error(),Some(32|33))=>{
                    for _ in 0..40{if n::restore_running(){return Ok(());}thread::sleep(Duration::from_millis(50));}
                    return Err("Phần mềm đang khởi động hoặc di chuyển dữ liệu. Không mở thêm tiến trình.".into());}
                Err(e)=>return Err(safe(e))
            }
        };
        let root=match temp.as_ref(){Some(t)=>t.path().to_path_buf(),None=>store::root().map_err(|e|e.to_string())?};
        fs::create_dir_all(&root).map_err(safe)?;
        let _lock=match fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).share_mode(0).open(root.join("even-agent-v2.lock")){
            Ok(lock)=>lock,
            Err(e) if !smoke&&matches!(e.raw_os_error(),Some(32|33))=>{
                for _ in 0..40{if n::restore_running(){return Ok(());}thread::sleep(Duration::from_millis(50));}
                return Err("Phần mềm đang khởi động ở tiến trình khác. Không mở thêm tiến trình.".into());
            }
            Err(e)=>return Err(safe(e))
        };
        let mut app=App::create(root,smoke)?;
        n::show(app.hwnd,true);
        if let Some(spec)=preview.as_deref(){
            let (mode,page)=spec.split_once('-').ok_or("UI_PREVIEW_ARGUMENT")?;
            n::set_theme(app.hwnd,if mode=="dark"{THEME_DARK}else{THEME_LIGHT},12);
            app.page=match page{"even"=>EVEN,"settings"=>SETTINGS,"sku"=>SKU,"info"=>INFO,"web"=>WEB,_=>return Err("UI_PREVIEW_PAGE".into())};
            let rows=vec![vec!["1".into(),"07/12/2026".into(),"14:26:31".into(),"SO-DEMO-003".into(),"1".into(),"201".into(),"3/3".into(),"201".into(),"201".into()],vec!["2".into(),"07/12/2026".into(),"14:24:09".into(),"SO-DEMO-003".into(),"100".into(),"201".into(),"2/3".into(),"101".into(),"200".into()],vec!["3".into(),"07/12/2026".into(),"14:20:18".into(),"SO-DEMO-003".into(),"100".into(),"201".into(),"1/3".into(),"1".into(),"100".into()]];
            n::grid_rows(app.h(HISTORY_GRID),&rows);
            n::grid_rows(app.h(SKU_GRID),&[vec!["1".into(),"10000001".into(),"Sản phẩm minh họa A".into(),"07/12/2026 09:15:00".into(),"07/12/2026 09:15:00".into()],vec!["2".into(),"10000002".into(),"Sản phẩm minh họa B".into(),"07/12/2026 09:20:00".into(),"07/12/2026 09:20:00".into()]]);
            n::set_text(app.h(SKU_STATE),"2 SKU");
            app.apply_print_controls(true,false);app.status("SUPRA SẴN SÀNG · Đã xác nhận thủ công · Nhập SO và Enter");
            n::set_text(app.h(PROFILE_STATE),"Dữ liệu kiểm thử giao diện · Không kết nối WMS");
            app.layout();
            // Run real native UI for screenshot capture without accessing production.
            let until=Instant::now()+Duration::from_secs(35);
            while Instant::now()<until{browser::pump()?;thread::sleep(Duration::from_millis(20));}
            unsafe{let _=DestroyWindow(app.hwnd);}return Ok(());
        }
        if smoke{
            // Synthetic UI smoke: no WMS, no account, no production data.
            app.page=INFO;app.layout();if !app.select_info(INFO_FIRST+4)||!n::get_text(app.h(INFO_BODY)).contains("SHA256"){return Err("UI_SMOKE_INFO".into());}
            app.select_info(INFO_FIRST);
            // Shell can be absent on a headless runner. Exercise the real close/restore path when available.
            if n::tray_install(app.hwnd){n::send(app.hwnd,WM_CLOSE,0,0);if n::visible(app.hwnd){return Err("UI_SMOKE_TRAY_HIDE".into());}n::tray_restore(app.hwnd);if !n::visible(app.hwnd){return Err("UI_SMOKE_TRAY_RESTORE".into());}n::tray_remove(app.hwnd);}
            for p in PAGES{app.page=p;app.layout();if n::window_size(app.hwnd).0==0{return Err("UI_SMOKE_SIZE".into());}}
            if app.controls.contains_key(&(NAV+3))||app.controls.contains_key(&(NAV+5))||app.controls[&HISTORY_GRID].page!=Some(EVEN)||app.controls[&HY_USER].page!=Some(SETTINGS)||app.controls[&CLIENT_USER].page!=Some(SETTINGS){return Err("UI_SMOKE_PAGE_GROUPS".into());}
            app.page=EVEN;app.layout();if !n::visible(app.h(HISTORY_GRID))||n::visible(app.h(HY_USER)){return Err("UI_SMOKE_EVEN_VISIBILITY".into());}
            app.page=SETTINGS;app.layout();if n::visible(app.h(HISTORY_GRID))||!n::visible(app.h(HY_USER)){return Err("UI_SMOKE_SETTINGS_VISIBILITY".into());}
            if n::get_text(app.h(NAV+EVEN))!="IN TEM CHẴN"||n::get_text(app.h(FOOTER))!=CREDIT{return Err("UI_SMOKE_LABEL".into());}
            // Exercise the exact Win32 control update used after manual readiness.
            // Synthetic state only: never contact WMS or print.
            let enabled=|h|unsafe{windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h).as_bool()};
            app.page=EVEN;app.layout();
            app.apply_print_controls(false,false);
            if enabled(app.h(SO)){return Err("UI_SMOKE_SO_INITIAL_LOCK".into());}
            app.apply_print_controls(true,false);
            if !enabled(app.h(SO))||enabled(app.h(READY))||n::get_text(app.h(READY))!="SUPRA ĐÃ SẴN SÀNG"{return Err("UI_SMOKE_SO_READY_UNLOCK".into());}
            app.activate_tab(SETTINGS)?;app.activate_tab(EVEN)?;
            if !enabled(app.h(SO)){return Err("UI_SMOKE_SO_TAB_PRESERVE".into());}
            app.apply_print_controls(true,true);
            if enabled(app.h(SO)){return Err("UI_SMOKE_SO_REVIEW_LOCK".into());}
            app.busy=true;app.apply_print_controls(true,false);
            if enabled(app.h(SO)){return Err("UI_SMOKE_SO_BUSY_LOCK".into());}
            app.busy=false;
            app.page=WEB;app.web_visible=true;app.web_page=Page::Print;
            for manual in [false,true]{
                app.manual_lock=manual;app.layout();if enabled(app.h(WEB_PARENTS[0]))==manual||!n::visible(app.h(WEB_PARENTS[0]))||!enabled(app.h(WEB_LOCK)){return Err("UI_SMOKE_MANUAL_WEB_LOCK".into());}
                app.busy=true;app.layout();if enabled(app.h(WEB_PARENTS[0]))||!n::visible(app.h(WEB_PARENTS[0]))||enabled(app.h(WEB_LOCK)){return Err("UI_SMOKE_BUSY_WEB_VISIBLE_LOCK".into());}
                app.busy=false;app.layout();if enabled(app.h(WEB_PARENTS[0]))==manual{return Err("UI_SMOKE_RESTORE_WEB_LOCK".into());}
            }
            app.manual_lock=false;app.page=EVEN;app.layout();
            let (_tx,rx)=mpsc::channel();app.startup=Some(rx);app.apply_print_controls(true,false);
            if enabled(app.h(SO)){return Err("UI_SMOKE_SO_STARTUP_LOCK".into());}
            app.startup=None;app.apply_print_controls(true,false);
            if !enabled(app.h(SO)){return Err("UI_SMOKE_SO_STARTUP_UNLOCK".into());}
            app.apply_print_controls(false,false);
            for (hour,expected) in [(5,true),(6,false),(17,false),(18,true),(23,true)]{
                n::set_theme(app.hwnd,THEME_AUTO,hour);
                if n::dark()!=expected{return Err("UI_SMOKE_THEME_SCHEDULE".into());}
            }
            n::set_theme(app.hwnd,THEME_DARK,12);
            if !n::dark(){return Err("UI_SMOKE_THEME_DARK".into());}
            n::set_theme(app.hwnd,THEME_LIGHT,0);
            if n::dark(){return Err("UI_SMOKE_THEME_LIGHT".into());}
            storage_dialog(app.hwnd,&app.root,true)?;
            n::set_theme(app.hwnd,THEME_DARK,12);
            storage_dialog(app.hwnd,&app.root,true)?;
            n::set_theme(app.hwnd,THEME_LIGHT,12);
            let mut d=n::Modal::new(app.hwnd,"Kiểm tra giao diện",480,220)?;
            d.label("CẢNH BÁO SKU",912,14,true,true,12,12,440,38)?;
            let edit=n::edit(d.hwnd,"TEST",933,13,ES_PASSWORD as u32,50)?;d.place(edit,12,56,440,48);
            if !n::edit_is_centered(edit){return Err("UI_SMOKE_EDIT_CENTER".into());}
            let grid=n::grid(d.hwnd,932,&[("SKU",160),("Tên sản phẩm",260)])?;n::warning_grid(grid);d.place(grid,12,114,440,52);n::grid_rows(grid,&[vec!["SKU-TEST".into(),"Dữ liệu giả lập".into()]]);
            let check=n::grid(d.hwnd,937,&[("SKU",160),("Tên",220)])?;n::grid_checkboxes(check);d.place(check,12,114,440,52);n::grid_rows(check,&[vec!["A".into(),"A".into()],vec!["B".into(),"B".into()]]);
            if n::grid_count(check)!=2||!n::grid_checked(check).is_empty(){return Err("UI_SMOKE_CHECKBOX_INITIAL".into());}
            n::grid_set_checked(check,1,true);if n::grid_checked(check)!=vec![1]{return Err("UI_SMOKE_CHECKBOX_SELECTION".into());}
            // Same control ID and native widget as the correction dialog. Test
            // both palettes, the grid background, and persistent checkbox state.
            n::set_theme(app.hwnd,THEME_DARK,12);
            if !n::grid_palette_matches(check)||!n::grid_palette_matches(app.h(HISTORY_GRID))||!n::grid_palette_matches(app.h(SKU_GRID)){return Err("UI_SMOKE_CHECKBOX_DARK_PALETTE".into());}
            if n::grid_checked(check)!=vec![1]{return Err("UI_SMOKE_CHECKBOX_DARK_STATE".into());}
            n::grid_set_checked(check,0,true);
            if n::grid_checked(check)!=vec![0,1]{return Err("UI_SMOKE_CHECKBOX_DARK_MULTI".into());}
            n::set_theme(app.hwnd,THEME_LIGHT,12);
            if !n::grid_palette_matches(check)||n::grid_checked(check)!=vec![0,1]{return Err("UI_SMOKE_CHECKBOX_LIGHT_PALETTE".into());}
            n::grid_set_checked(check,1,false);
            if n::grid_checked(check)!=vec![0]{return Err("UI_SMOKE_CHECKBOX_LIGHT_STATE".into());}
            n::info(d.hwnd,"Kiểm tra thông báo","Dữ liệu giả lập");if !n::toast_active(){return Err("UI_SMOKE_TOAST".into());}n::dismiss_toast();drop(d);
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
        if !n::tray_install(app.hwnd){n::warn(app.hwnd,"Khay hệ thống","Chưa đăng ký được biểu tượng khay. Nút X sẽ thu nhỏ xuống thanh tác vụ thay vì đóng ứng dụng.");}
        if auto_enabled(){if set_auto(true).is_err(){n::warn(app.hwnd,"Tự khởi động","Không cập nhật được đường dẫn tự khởi động sang phiên bản mới.");}}
        if let Err(e)=app.start_browser(){app.status("Không khởi động được WMS. Cần WebView2 Runtime.");n::warn(app.hwnd,"Lỗi trình duyệt",&e);}
        app.startup_session();unsafe{SetTimer(Some(app.hwnd),4,30_000,None);}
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
                if app.restart{break 'main;}
                app.check_generation();app.check_startup();
            }
            let got=unsafe{GetMessageW(&mut msg,None,0,0)}.0;
            if got<=0{break;}
            if msg.message==WM_KEYDOWN&&msg.hwnd==app.h(SO)&&msg.wParam.0==VK_RETURN.0 as usize{
                if let Err(e)=app.print(){n::warn(app.hwnd,"IN TEM CHẴN · Cần xác nhận",&e);}
            }else{unsafe{let _=TranslateMessage(&msg);DispatchMessageW(&msg);}}
            app.check_generation();app.check_startup();
        }
        let restart=app.restart;
        n::tray_remove(app.hwnd);app.views.take();unsafe{let _=DestroyWindow(app.hwnd);}
        drop(app);drop(_lock);drop(_global);
        if restart{std::process::Command::new(std::env::current_exe().map_err(safe)?).spawn().map_err(|_|"Dữ liệu đã chuyển thành công. Hãy mở lại EXE để sử dụng vị trí mới.".to_string())?;}
        Ok(())
    })();
    unsafe{CoUninitialize();}result
}
