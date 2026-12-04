//! XLSX reports compatible with baseline column meanings, typed dates and counts.
//! Business data remains local. Never interpret data as formulas.
use crate::journal::{HistoryRow,EvenPrintEntry,CartonCorrection,result_label,timestamp};
use rust_xlsxwriter::{Workbook,Worksheet,Format,Color,FormatAlign,XlsxError};
use std::path::Path;

fn safe_excel(s:&str)->String{
    let mut value=String::new();
    if s.chars().next().is_some_and(|c|"=+-@\t\r".contains(c)){value.push('\'');}
    value.push_str(s);value.chars().filter(|c|!c.is_control()).take(160).collect()
}
fn invalid()->XlsxError{XlsxError::ParameterError("INVALID_REPORT_RECORD".into())}
fn row_num(i:usize)->Result<u32,XlsxError>{
    let r=u32::try_from(i+1).map_err(|_|invalid())?;
    if r>=1_048_576{return Err(invalid());}Ok(r)
}
fn header(ws:&mut Worksheet,columns:&[&str],dark:Option<u32>)->Result<(),XlsxError>{
    let mut fmt=Format::new().set_bold().set_background_color(Color::RGB(dark.unwrap_or(0xADD8E6)));
    if dark.is_some(){fmt=fmt.set_font_color(Color::White);}
    for (i,title) in columns.iter().enumerate(){ws.write_string_with_format(0,i as u16,*title,&fmt)?;}
    ws.set_freeze_panes(1,0)?;Ok(())
}
fn widths(ws:&mut Worksheet,values:&[f64])->Result<(),XlsxError>{
    for(i,w) in values.iter().enumerate(){ws.set_column_width(i as u16,*w)?;}Ok(())
}
fn filter(ws:&mut Worksheet,n:usize,last:u16)->Result<(),XlsxError>{
    if n>0{ws.autofilter(0,0,row_num(n-1)?,last)?;}Ok(())
}
pub fn history(path:&Path,rows:&[HistoryRow])->Result<(),XlsxError>{
    let mut wb=Workbook::new();let ws=wb.add_worksheet();ws.set_name("Lịch sử in tem")?;
    header(ws,&["Ngày","Bắt đầu","Kết thúc","Thời gian xử lí (giây)","Nhân sự","Mã SO","Mã DO","Số SKU","Số kiện","Pcs","Kết quả","Điểm"],None)?;
    widths(ws,&[16.,14.,14.,25.,26.,26.,26.,20.,20.,20.,42.,20.])?;
    for(i,r) in rows.iter().enumerate(){
        let at=row_num(i)?;
        for(c,s) in [(0,&r.date),(1,&r.start),(2,&r.end),(4,&r.person),(5,&r.so),(6,&r.delivery)]{
            ws.write_string(at,c,safe_excel(s))?;
        }
        ws.write_number(at,3,r.seconds as f64)?;
        for(c,n) in [(7,r.sku_count),(8,r.parcel_count),(9,r.pcs)]{
            ws.write_string(at,c,n.map(|v|v.to_string()).unwrap_or_else(||"Chưa có dữ liệu".into()))?;
        }
        ws.write_string(at,10,safe_excel(result_label(&r.result)))?;
        ws.write_string(at,11,r.points.as_ref().map(ToString::to_string).unwrap_or_else(||"Chưa có dữ liệu".into()))?;
    }
    filter(ws,rows.len(),11)?;wb.save(path)
}
pub fn print_day(path:&Path,rows:&[EvenPrintEntry])->Result<(),XlsxError>{
    let mut wb=Workbook::new();let ws=wb.add_worksheet();ws.set_name("Lịch sử in tem")?;
    header(ws,&["STT","Ngày","Giờ in","SO","Số kiện"],Some(0x17304C))?;
    widths(ws,&[8.,16.,14.,30.,12.])?;
    let date_format=Format::new().set_num_format("dd/mm/yyyy");
    let time_format=Format::new().set_num_format("hh:mm:ss");
    let mut ordered=rows.to_vec();ordered.sort_by_key(|r|timestamp(&r.confirmed_at));
    for(i,r) in ordered.iter().enumerate(){
        let at=row_num(i)?;let dt=timestamp(&r.confirmed_at).ok_or_else(invalid)?;
        ws.write_number(at,0,at as f64)?;
        ws.write_datetime_with_format(at,1,dt.date(),&date_format)?;
        ws.write_datetime_with_format(at,2,dt.time(),&time_format)?;
        ws.write_string(at,3,&r.so)?;ws.write_number(at,4,r.cartons as f64)?;
    }
    ws.autofilter(0,0,rows.len() as u32,4)?;wb.save(path)
}
pub fn corrections(path:&Path,rows:&[CartonCorrection])->Result<(),XlsxError>{
    let mut wb=Workbook::new();let ws=wb.add_worksheet();ws.set_name("Báo cáo sửa kiện")?;
    header(ws,&["Mã SO","Thời gian sửa kiện","Số kiện trước khi sửa","Số kiện sau khi sửa","Lý do sửa"],Some(0x193454))?;
    widths(ws,&[26.,23.,24.,24.,65.])?;ws.set_row_height(0,30)?;
    let date_format=Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    let reason_fmt=Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let mut ordered=rows.to_vec();ordered.sort_by_key(|r|timestamp(&r.corrected_at));
    for(i,r) in ordered.iter().enumerate(){
        let at=row_num(i)?;let dt=timestamp(&r.corrected_at).ok_or_else(invalid)?;
        ws.write_string(at,0,safe_excel(&r.so))?;
        ws.write_datetime_with_format(at,1,dt,&date_format)?;
        if !r.before_count.is_empty() && r.before_count.bytes().all(|b|b.is_ascii_digit()){
            if let Ok(n)=r.before_count.parse::<i32>(){ws.write_number(at,2,n as f64)?;}
            else{ws.write_string(at,2,safe_excel(&r.before_count))?;}
        }else{ws.write_string(at,2,safe_excel(&r.before_count))?;}
        ws.write_number(at,3,r.after_count as f64)?;
        ws.write_string_with_format(at,4,safe_excel(&r.reason),&reason_fmt)?;
    }
    filter(ws,rows.len(),4)?;wb.save(path)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn safe_text_and_three_reports(){
        assert_eq!(safe_excel("=1+1"),"'=1+1");
        let root=std::env::temp_dir().join(format!("wms-reports-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        history(&root.join("history.xlsx"),&[HistoryRow{date:"04/12/2026".into(),person:"Test".into(),..Default::default()}]).unwrap();
        print_day(&root.join("prints.xlsx"),&[EvenPrintEntry{confirmed_at:"2026-12-04T07:00:00".into(),so:"SO_123".into(),cartons:2}]).unwrap();
        corrections(&root.join("corrections.xlsx"),&[CartonCorrection{id:"test".into(),so:"SO_123".into(),corrected_at:"2026-12-04T07:00:00".into(),before_count:"1.5".into(),after_count:2,reason:"Test".into()}]).unwrap();
        for f in ["history.xlsx","prints.xlsx","corrections.xlsx"]{assert!(std::fs::read(root.join(f)).unwrap().starts_with(b"PK"));}
        std::fs::remove_dir_all(root).unwrap();
    }
}
