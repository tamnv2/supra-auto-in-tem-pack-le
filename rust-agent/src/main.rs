#![cfg_attr(windows, windows_subsystem="windows")]
#[cfg(windows)]
fn main(){
    if let Err(e)=supra_even_agent::app::run(){
        if !std::env::args().any(|a|a=="--ui-smoke"||a=="--webview-smoke"){supra_even_agent::native::warn(windows::Win32::Foundation::HWND::default(),supra_even_agent::PRODUCT_NAME,&e);}
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main(){eprintln!("Windows x64 only");std::process::exit(1);}
