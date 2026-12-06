#![cfg_attr(windows, windows_subsystem="windows")]
#[cfg(windows)]
fn main(){
    if let Err(e)=ho_tro_nghiep_vu_hang_chan::app::run(){
        if !std::env::args().any(|a|a=="--ui-smoke"||a=="--webview-smoke"||a=="--profile-smoke"){ho_tro_nghiep_vu_hang_chan::native::warn(windows::Win32::Foundation::HWND::default(),ho_tro_nghiep_vu_hang_chan::PRODUCT_NAME,&e);}
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main(){eprintln!("Windows x64 only");std::process::exit(1);}
