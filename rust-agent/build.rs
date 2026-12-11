use std::{env,fs,path::PathBuf};
fn put16(v:&mut Vec<u8>,x:u16){v.extend_from_slice(&x.to_le_bytes());}
fn put32(v:&mut Vec<u8>,x:u32){v.extend_from_slice(&x.to_le_bytes());}
fn image(n:u32)->Vec<u8>{
    let mut v=vec![];let mask=((n+31)/32)*4*n;
    put32(&mut v,40);put32(&mut v,n);put32(&mut v,n*2);put16(&mut v,1);put16(&mut v,32);put32(&mut v,0);put32(&mut v,n*n*4+mask);
    for _ in 0..4{put32(&mut v,0);}
    for y in (0..n).rev(){for x in 0..n{
        let (u,w)=((x as f64+0.5)/n as f64,(y as f64+0.5)/n as f64);
        let mut c=[26,43,69,255];
        // Parcel / label: navy frame, ivory carton, fold and blue barcode.
        if (0.18..0.82).contains(&u)&&(0.24..0.78).contains(&w){c=[248,250,252,255];}
        if (0.18..0.82).contains(&u)&&(0.22..0.31).contains(&w){c=[194,210,230,255];}
        if (0.46..0.54).contains(&u)&&(0.22..0.42).contains(&w){c=[30,102,175,255];}
        if (0.28..0.72).contains(&u)&&(0.48..0.69).contains(&w){
            let stripe=((u-0.28)*27.) as u32;if matches!(stripe,0|2|3|5|8|9|11){c=[26,43,69,255];}
        }
        v.extend_from_slice(&[c[2],c[1],c[0],c[3]]);
    }}
    v.resize(v.len()+mask as usize,0);v
}
fn main(){
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    println!("cargo:rerun-if-env-changed=HY1_PROFILE_FILE");
    let data=match env::var_os("HY1_PROFILE_FILE"){
        Some(path)=>{
            use sha2::{Sha256,Digest};
            let bytes=fs::read(path).expect("HY1 profile unavailable");
            assert_eq!(format!("{:x}",Sha256::digest(&bytes)),"6fb9e7c467d8b85d44d8bd713b6f6571c0950672f456ed34066637a3734e8e20","HY1 profile integrity check failed");
            bytes
        }
        None=>Vec::new()
    };
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("hy1-profile.json"),data).expect("prepare embedded profile");
    let sizes=[16u32,24,32,48,64,128,256];
    let images:Vec<_>=sizes.iter().copied().map(image).collect();
    let mut ico=vec![];put16(&mut ico,0);put16(&mut ico,1);put16(&mut ico,sizes.len() as u16);
    let mut offset=6+16*sizes.len() as u32;
    for (n,data) in sizes.iter().zip(&images){
        ico.extend_from_slice(&[if *n==256{0}else{*n as u8},if *n==256{0}else{*n as u8},0,0]);
        put16(&mut ico,1);put16(&mut ico,32);put32(&mut ico,data.len() as u32);put32(&mut ico,offset);offset+=data.len() as u32;
    }
    for data in images{ico.extend_from_slice(&data);}
    let path=PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("supra-even.ico");fs::write(&path,ico).unwrap();
    let mut res=winresource::WindowsResource::new();
    res.set_icon(path.to_str().unwrap()).set("ProductName","Hỗ trợ nghiệp vụ hàng chẵn")
      .set("FileDescription","Hỗ trợ nghiệp vụ hàng chẵn")
      .set("CompanyName","tamnv2 Pick Pack 1291")
      .set("ProductVersion","2.0.12").set("FileVersion","2.0.12");
    res.set_manifest(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<assemblyIdentity version="2.0.12.0" processorArchitecture="*" name="Supra.HangChan" type="win32"/>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness><longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware></windowsSettings></application>
</assembly>"#);
    res.compile().expect("embed Windows icon and version metadata");
}
