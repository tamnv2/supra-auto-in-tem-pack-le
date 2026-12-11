//! Business exports only, deliberately no technical log export.
use crate::store::{timestamp,BusinessStore};
use chrono::NaiveDate;
use rust_xlsxwriter::{Color,Format,Workbook};
use std::{error::Error,path::Path};
type Result<T>=std::result::Result<T,Box<dyn Error>>;
fn safe(s:&str)->String {
    let mut r=String::new();
    if s.starts_with(['=','+','-','@','\t','\r']){r.push('\'');}
    r.extend(s.chars().filter(|c|!c.is_control()));
    r.chars().take(160).collect()
}
pub fn print_day(store:&BusinessStore,path:&Path,day:NaiveDate)->Result<usize>{
    let rows=store.prints(day)?;
    let mut book=Workbook::new();
    let sheet=book.add_worksheet();
    sheet.set_name("Lịch sử in tem")?;
    let header=Format::new().set_bold().set_background_color(Color::RGB(0x17304C)).set_font_color(Color::White);
    let date=Format::new().set_num_format("dd/mm/yyyy");
    let time=Format::new().set_num_format("hh:mm:ss");
    for (i,h) in ["STT","Ngày","Giờ in","SO","Số tem","Tổng kiện SO","Lượt in","Từ kiện","Đến kiện"].iter().enumerate(){sheet.write_string_with_format(0,i as u16,*h,&header)?;}
    for (i,r) in rows.iter().enumerate(){let row=(i+1) as u32;let dt=timestamp(&r.confirmed_at)?;
        sheet.write_number(row,0,row as f64)?;
        sheet.write_datetime_with_format(row,1,dt.date(),&date)?;
        sheet.write_datetime_with_format(row,2,dt.time(),&time)?;
        sheet.write_string(row,3,&r.so)?;
        sheet.write_number(row,4,r.cartons as f64)?;
        if let Some(b)=&r.batch{
            sheet.write_number(row,5,b.total as f64)?;
            sheet.write_string(row,6,r.batch_label())?;
            sheet.write_number(row,7,b.begin as f64)?;
            sheet.write_number(row,8,b.finish as f64)?;
        }
    }
    for (i,w) in [8.,16.,14.,30.,12.,16.,12.,12.,12.].iter().enumerate(){sheet.set_column_width(i as u16,*w)?;}
    sheet.set_freeze_panes(1,0)?;
    sheet.autofilter(0,0,rows.len() as u32,8)?;
    book.save(path)?;Ok(rows.len())
}
pub fn corrections(store:&BusinessStore,path:&Path,from:Option<NaiveDate>,to:Option<NaiveDate>)->Result<usize>{
    let mut rows=store.corrections(from,to)?;
    rows.sort_by_key(|r|timestamp(&r.corrected_at).ok());
    let mut book=Workbook::new();let sheet=book.add_worksheet();sheet.set_name("Báo cáo sửa kiện")?;
    let header=Format::new().set_bold().set_background_color(Color::RGB(0x193454)).set_font_color(Color::White);
    let date=Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    let wrap=Format::new().set_text_wrap();
    for (i,h) in ["Mã SO","Thời gian sửa kiện","Số kiện trước khi sửa","Số kiện sau khi sửa","Lý do sửa","SKU ảnh hưởng"].iter().enumerate(){sheet.write_string_with_format(0,i as u16,*h,&header)?;}
    sheet.set_row_height(0,30.)?;
    for (i,r) in rows.iter().enumerate(){let row=(i+1) as u32;
        sheet.write_string(row,0,safe(&r.so))?;
        sheet.write_datetime_with_format(row,1,timestamp(&r.corrected_at)?,&date)?;
        if !r.before_count.is_empty()&&r.before_count.bytes().all(|b|b.is_ascii_digit()){
            if let Ok(n)=r.before_count.parse::<i32>(){sheet.write_number(row,2,n as f64)?;}else{sheet.write_string(row,2,safe(&r.before_count))?;}
        }else{sheet.write_string(row,2,safe(&r.before_count))?;}
        sheet.write_number(row,3,r.after_count as f64)?;
        sheet.write_string_with_format(row,4,&r.reason,&wrap)?;
        let codes=r.affected_skus.join(", ");
        let cell=if codes.encode_utf16().count()>32000{format!("{} SKU — xem sheet Chi tiết SKU",r.affected_skus.len())}else{codes};
        sheet.write_string_with_format(row,5,&cell,&wrap)?;
    }
    for (i,w) in [26.,23.,24.,24.,65.,65.].iter().enumerate(){sheet.set_column_width(i as u16,*w)?;}
    sheet.set_freeze_panes(1,0)?;
    if !rows.is_empty(){sheet.autofilter(0,0,rows.len() as u32,5)?;}
    if rows.iter().any(|r|!r.affected_skus.is_empty()){
        let detail=book.add_worksheet();detail.set_name("Chi tiết SKU")?;
        for (i,h) in ["Mã SO","Thời gian sửa kiện","SKU","Mã lượt sửa"].iter().enumerate(){detail.write_string_with_format(0,i as u16,*h,&header)?;}
        let mut row=1u32;
        for r in &rows{for sku in &r.affected_skus{
            detail.write_string(row,0,&r.so)?;detail.write_datetime_with_format(row,1,timestamp(&r.corrected_at)?,&date)?;
            detail.write_string(row,2,sku)?;detail.write_string(row,3,&r.id)?;row+=1;
        }}
        for (i,w) in [26.,23.,24.,38.].iter().enumerate(){detail.set_column_width(i as u16,*w)?;}
        detail.set_freeze_panes(1,0)?;detail.autofilter(0,0,row-1,3)?;
    }
    book.save(path)?;Ok(rows.len())
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::store::PrintEntry;
    #[test]fn xlsx_written_and_day_filter(){
        let dir=tempfile::tempdir().unwrap();let mut store=BusinessStore::new(dir.path().into());
        let day=NaiveDate::from_ymd_opt(2026,12,6).unwrap();
        store.append_print(&PrintEntry{confirmed_at:"2026-12-06T20:00:00".into(),so:"SO123".into(),cartons:2,batch:None}).unwrap();
        let out=dir.path().join("history.xlsx");assert_eq!(print_day(&store,&out,day).unwrap(),1);
        assert_eq!(&std::fs::read(out).unwrap()[..2],b"PK");
    }
}
