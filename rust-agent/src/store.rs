//! Compatible local business records. No technical logs, uploads, or credentials.
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Serialize, Deserialize, de::DeserializeOwned};
use std::{cell::RefCell,collections::{HashMap,HashSet},fs::{self,OpenOptions},io::{self,BufRead,BufReader,Write},path::{Path,PathBuf}};
use crate::workflow::{valid_code,valid_so};
fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData,"Dữ liệu nghiệp vụ không hợp lệ.") }
fn json_err(_:serde_json::Error)->io::Error { invalid() }
pub(crate) fn timestamp(value:&str)->io::Result<NaiveDateTime> {
    value.parse::<NaiveDateTime>().or_else(|_| chrono::DateTime::parse_from_rfc3339(value).map(|t|t.naive_local())).map_err(|_|invalid())
}
fn lines<T:DeserializeOwned>(path:&Path)->io::Result<Vec<T>> {
    let f=match fs::File::open(path){Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e)};
    let mut rows=Vec::new(); for line in BufReader::new(f).lines(){let line=line?;if !line.trim().is_empty(){rows.push(serde_json::from_str(&line).map_err(json_err)?);}} Ok(rows)
}
fn append<T:Serialize>(path:&Path,row:&T)->io::Result<()> {
    let mut f=OpenOptions::new().create(true).append(true).open(path)?;
    let mut bytes=serde_json::to_vec(row).map_err(json_err)?; bytes.push(b'\n');f.write_all(&bytes)?;f.sync_all()
}
pub fn root()->io::Result<PathBuf> {Ok(crate::storage::location()?.root)}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq,Eq)]
#[serde(rename_all="PascalCase")]
pub struct PrintEntry {
    pub confirmed_at:String, #[serde(rename="SO")] pub so:String,pub cartons:u32,
    #[serde(default,skip_serializing_if="Option::is_none")] pub batch:Option<PrintBatch>
}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq,Eq)]
#[serde(rename_all="PascalCase")]
pub struct PrintBatch {pub attempt:String,pub total:u32,pub begin:u32,pub finish:u32}
impl PrintEntry{
    pub fn batch_label(&self)->String{self.batch.as_ref().map(|b|format!("{}/{}",(b.begin-1)/100+1,crate::workflow::batch_count(b.total))).unwrap_or_default()}
}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq,Eq)]
pub struct PrintProgress{pub so:String,pub attempt:String,pub total:u32,pub sent:u32,pub pending:Option<PrintEntry>}
impl PrintProgress{
    fn valid(&self)->bool{
        valid_so(&self.so)&&!self.attempt.is_empty()&&self.total>0&&self.sent<=self.total&&
        (self.sent==self.total||self.sent%100==0)&&self.pending.as_ref().map_or(true,|r|{
            r.day().is_ok()&&r.so==self.so&&r.batch.as_ref().is_some_and(|b|b.attempt==self.attempt&&b.total==self.total&&crate::workflow::next_batch(self.total,self.sent)==Some((b.begin,b.finish)))
        })
    }
}
impl PrintEntry {
    fn day(&self)->io::Result<NaiveDate>{
        if self.cartons==0||!valid_so(&self.so){return Err(invalid());}
        if let Some(b)=&self.batch{
            if b.attempt.is_empty()||b.begin==0||crate::workflow::next_batch(b.total,b.begin-1)!=Some((b.begin,b.finish))||self.cartons!=b.finish-b.begin+1{return Err(invalid());}
        }
        Ok(timestamp(&self.confirmed_at)?.date())
    }
}
// Read historical SO identifiers once per process/root, not on each scan. Never invent old batch ranges.
thread_local!{static HISTORY_SO:RefCell<Option<(PathBuf,HashSet<String>)>>=RefCell::new(None);}
pub struct BusinessStore { root:PathBuf }
impl BusinessStore {
    pub fn new(root:PathBuf)->Self{Self{root}}
    pub fn history_dir(&self)->PathBuf{self.root.join("PrintHistory")}
    pub fn prints(&self,day:NaiveDate)->io::Result<Vec<PrintEntry>>{
        let mut rows:Vec<PrintEntry>=lines(&self.history_dir().join(format!("{day}.jsonl")))?;
        for r in &rows{if r.day()?!=day{return Err(invalid());}}
        // Newest first; reverse append order for equal timestamps.
        rows.reverse();rows.sort_by_key(|r|std::cmp::Reverse(timestamp(&r.confirmed_at).ok()));Ok(rows)
    }
    pub fn append_print(&mut self,row:&PrintEntry)->io::Result<()>{
        let day=row.day()?;fs::create_dir_all(self.history_dir())?;
        if row.batch.is_some()&&self.batch_saved(row)?{return Ok(());}
        append(&self.history_dir().join(format!("{day}.jsonl")),row)?;
        HISTORY_SO.with(|cache|{if let Some((root,codes))=cache.borrow_mut().as_mut(){if root==&self.root{codes.insert(row.so.clone());}}});Ok(())
    }
    pub fn batch_saved(&self,row:&PrintEntry)->io::Result<bool>{
        let Some(b)=&row.batch else{return Ok(false);};
        let rows=self.prints(row.day()?)?;
        let mut found=false;
        for r in rows{if r.so==row.so&&r.batch.as_ref().is_some_and(|v|v.attempt==b.attempt&&v.begin==b.begin){
            if r.batch!=row.batch||r.cartons!=row.cartons{return Err(invalid());}found=true;
        }}Ok(found)
    }
    pub fn historical_so(&self,so:&str)->io::Result<bool>{
        if !valid_so(so){return Err(invalid());}
        HISTORY_SO.with(|cache|{
            let mut cache=cache.borrow_mut();
            if cache.as_ref().map_or(true,|(root,_)|root!=&self.root){
                let mut codes=HashSet::new();
                match fs::read_dir(self.history_dir()){
                    Ok(entries)=>for e in entries{let p=e?.path();if p.extension().and_then(|v|v.to_str())==Some("jsonl"){
                        for r in lines::<PrintEntry>(&p)?{r.day()?;codes.insert(r.so);}
                    }},
                    Err(e)if e.kind()==io::ErrorKind::NotFound=>{},
                    Err(e)=>return Err(e),
                }
                *cache=Some((self.root.clone(),codes));
            }
            Ok(cache.as_ref().is_some_and(|(_,codes)|codes.contains(so)))
        })
    }
    fn progress_path(&self,so:&str)->io::Result<PathBuf>{
        if !valid_so(so){return Err(invalid());}
        Ok(self.history_dir().join("progress").join(format!("so-{so}.json")))
    }
    pub fn print_progress(&self,so:&str)->io::Result<Option<PrintProgress>>{
        let p=self.progress_path(so)?;
        let f=match fs::File::open(p){Ok(f)=>f,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
        let v:PrintProgress=serde_json::from_reader(f).map_err(json_err)?;
        if !v.valid()||v.so!=so{return Err(invalid());}Ok(Some(v))
    }
    pub fn save_print_progress(&self,v:&PrintProgress)->io::Result<()>{
        if !v.valid(){return Err(invalid());}
        let path=self.progress_path(&v.so)?;let dir=path.parent().ok_or_else(invalid)?;
        fs::create_dir_all(dir)?;
        let mut tmp=tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(tmp.as_file_mut(),v).map_err(json_err)?;
        tmp.as_file_mut().sync_all()?;tmp.persist(path).map_err(|e|e.error)?;Ok(())
    }
    pub fn corrections(&self,from:Option<NaiveDate>,to:Option<NaiveDate>)->io::Result<Vec<Correction>>{
        if matches!((from,to),(Some(a),Some(b)) if a>b){return Err(invalid());}
        let rows:Vec<Correction>=lines(&self.root.join("carton-corrections.jsonl"))?;
        let mut seen=HashSet::new();let mut result=vec![];
        for r in rows{let d=r.day()?;if seen.insert(r.id.clone()) && from.map_or(true,|f|d>=f) && to.map_or(true,|t|d<=t){result.push(r);}}
        Ok(result)
    }
    pub fn append_correction(&mut self,row:&Correction)->io::Result<()>{
        row.day()?; if row.before_count.trim().is_empty() || row.before_count.encode_utf16().count()>40 || row.before_count.chars().any(char::is_control) || row.reason.encode_utf16().count()>300{return Err(invalid());}
        fs::create_dir_all(&self.root)?;
        let path=self.root.join("carton-corrections.jsonl");append(&path,row)?;
        let found=BufReader::new(fs::File::open(path)?).lines().filter_map(Result::ok).filter_map(|l|serde_json::from_str::<Correction>(&l).ok()).any(|r|&r==row);
        if found{Ok(())}else{Err(invalid())}
    }
}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq,Eq)]
#[serde(rename_all="PascalCase")]
pub struct Correction {pub id:String,#[serde(rename="SO")]pub so:String,pub corrected_at:String,pub before_count:String,pub after_count:u32,pub reason:String,#[serde(default,skip_serializing_if="Vec::is_empty")]pub affected_skus:Vec<String>}
impl Correction {
    fn day(&self)->io::Result<NaiveDate>{
        if self.id.trim().is_empty() || !valid_so(&self.so) || !(1..=999999).contains(&self.after_count) || self.reason.trim().is_empty()||self.affected_skus.len()>8000||self.affected_skus.iter().any(|s|!valid_code(s,1))||self.affected_skus.iter().collect::<HashSet<_>>().len()!=self.affected_skus.len(){return Err(invalid());}Ok(timestamp(&self.corrected_at)?.date())
    }
}
#[derive(Clone,Serialize,Deserialize,Debug,PartialEq,Eq)]
#[serde(rename_all="PascalCase")]
pub struct WatchItem {#[serde(rename="SKU")]pub sku:String,pub added_at:String,pub updated_at:String,#[serde(default)]pub product_name:String}
pub fn normalize(s:&str)->String{s.trim().to_uppercase()}
pub fn read_watch(root:&Path)->io::Result<Vec<WatchItem>>{
    let path=root.join("sku-watch.json");
    let f=match fs::File::open(path){Ok(f)=>f,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e)};
    let mut rows:Vec<WatchItem>=serde_json::from_reader(f).map_err(json_err)?;
    let mut seen=HashSet::new();
    for row in &rows{let sku=normalize(&row.sku);if !valid_code(&sku,1)||!seen.insert(sku){return Err(invalid());}timestamp(&row.added_at)?;timestamp(&row.updated_at)?;}
    rows.sort_by_key(|r|timestamp(&r.added_at).ok());Ok(rows)
}
/// Atomically replace the SKU file without touching other business data.
pub fn write_watch(root:&Path,rows:&[WatchItem])->io::Result<()> {
    let mut seen=HashSet::new();
    for r in rows{let sku=normalize(&r.sku);if !valid_code(&sku,1)||!seen.insert(sku){return Err(invalid());}timestamp(&r.added_at)?;timestamp(&r.updated_at)?;}
    fs::create_dir_all(root)?;
    let mut temp=tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer_pretty(temp.as_file_mut(),rows).map_err(json_err)?;
    temp.as_file_mut().sync_all()?;
    temp.persist(root.join("sku-watch.json")).map_err(|e|e.error)?;
    Ok(())
}
/// Prepare CRUD updates in memory. Caller must persist atomically and invalidate cache after failure.
pub fn add_watch(rows:&mut Vec<WatchItem>,sku:&str,now:&str)->io::Result<()>{
    let sku=normalize(sku);timestamp(now)?;
    if !valid_code(&sku,1)||rows.iter().any(|r|normalize(&r.sku)==sku){return Err(invalid());}
    rows.push(WatchItem{sku,added_at:now.into(),updated_at:now.into(),product_name:String::new()});Ok(())
}
pub fn edit_watch(rows:&mut [WatchItem],old:&str,new:&str,now:&str)->io::Result<()>{
    let old=normalize(old);let new=normalize(new);timestamp(now)?;
    let i=rows.iter().position(|r|normalize(&r.sku)==old).ok_or_else(invalid)?;
    if !valid_code(&new,1)||rows.iter().enumerate().any(|(j,r)|j!=i&&normalize(&r.sku)==new){return Err(invalid());}
    if old!=new{rows[i].sku=new;rows[i].product_name.clear();rows[i].updated_at=now.into();}Ok(())
}
pub fn delete_watch(rows:&mut Vec<WatchItem>,sku:&str)->io::Result<()>{
    let i=rows.iter().position(|r|normalize(&r.sku)==normalize(sku)).ok_or_else(invalid)?;rows.remove(i);Ok(())
}
pub fn learn_names(rows:&mut [WatchItem],matches:&[(String,String)],now:&str)->io::Result<bool>{
    timestamp(now)?;let mut names:HashMap<String,HashSet<String>>=HashMap::new();
    for (sku,name) in matches{if !name.trim().is_empty(){names.entry(normalize(sku)).or_default().insert(name.trim().into());}}
    let mut changed=false;
    for row in rows {if let Some(values)=names.get(&normalize(&row.sku)){if values.len()==1{let name=values.iter().next().unwrap();if &row.product_name!=name{row.product_name=name.clone();row.updated_at=now.into();changed=true;}}}}
    Ok(changed)
}
#[cfg(test)]
mod tests{
    use super::*;
    const NOW:&str="2026-12-06T20:00:00";
    #[test]fn history_newest_first_even_when_appended_out_of_order(){
        let d=tempfile::tempdir().unwrap();let mut store=BusinessStore::new(d.path().into());
        for (so,confirmed_at) in [("SO123","2026-12-06T20:00:00"),("SO124","2026-12-06T21:00:00"),("SO125","2026-12-06T19:00:00"),("SO126","2026-12-06T21:00:00")]{
            store.append_print(&PrintEntry{so:so.into(),confirmed_at:confirmed_at.into(),cartons:2,batch:None}).unwrap();
        }
        let rows=store.prints(NaiveDate::from_ymd_opt(2026,12,6).unwrap()).unwrap();
        assert_eq!(rows.iter().map(|r|r.so.as_str()).collect::<Vec<_>>(),vec!["SO126","SO124","SO123","SO125"]);
    }
    #[test]fn batch_progress_durable_and_idempotent(){
        let d=tempfile::tempdir().unwrap();let mut store=BusinessStore::new(d.path().into());
        let row=PrintEntry{confirmed_at:NOW.into(),so:"SO123".into(),cartons:100,batch:Some(PrintBatch{attempt:"a".into(),total:201,begin:1,finish:100})};
        let mut p=PrintProgress{so:"SO123".into(),attempt:"a".into(),total:201,sent:0,pending:Some(row.clone())};
        store.save_print_progress(&p).unwrap();assert_eq!(store.print_progress("SO123").unwrap(),Some(p.clone()));
        store.append_print(&row).unwrap();store.append_print(&row).unwrap();assert!(store.batch_saved(&row).unwrap());
        p.sent=100;p.pending=None;store.save_print_progress(&p).unwrap();
        assert_eq!(store.print_progress("SO123").unwrap(),Some(p));assert_eq!(store.prints(row.day().unwrap()).unwrap().len(),1);assert!(store.historical_so("SO123").unwrap());assert!(!store.historical_so("SO999").unwrap());
    }
    #[test]fn wire_format(){
        let r:PrintEntry=serde_json::from_str(r#"{"ConfirmedAt":"2026-12-06T20:00:00","SO":"SO123","Cartons":2}"#).unwrap();
        assert_eq!(r.day().unwrap().to_string(),"2026-12-06");assert_eq!(serde_json::to_value(r).unwrap()["SO"],"SO123");
    }
    #[test]fn corrections_keep_legacy_and_selected_skus(){
        let legacy:Correction=serde_json::from_str(r#"{"Id":"old","SO":"SO123","CorrectedAt":"2026-12-06T20:00:00","BeforeCount":"1","AfterCount":2,"Reason":"Sai số kiện"}"#).unwrap();
        assert!(legacy.affected_skus.is_empty());
        let d=tempfile::tempdir().unwrap();let mut store=BusinessStore::new(d.path().into());
        store.append_correction(&legacy).unwrap();
        let new=Correction{id:"new".into(),affected_skus:vec!["10000001".into(),"10000002".into()],reason:"SKU ảnh hưởng".into(),..legacy.clone()};
        store.append_correction(&new).unwrap();assert_eq!(store.corrections(None,None).unwrap(),vec![legacy,new]);
    }
    #[test]fn watch_crud_and_conflicting_names(){
        let mut rows=vec![];add_watch(&mut rows," abc ",NOW).unwrap();assert!(add_watch(&mut rows,"ABC",NOW).is_err());
        assert!(!learn_names(&mut rows,&[("ABC".into(),"A".into()),("ABC".into(),"B".into())],NOW).unwrap());
        assert!(learn_names(&mut rows,&[("ABC".into(),"A".into())],NOW).unwrap());assert_eq!(rows[0].product_name,"A");
        edit_watch(&mut rows,"ABC","XYZ",NOW).unwrap();assert!(rows[0].product_name.is_empty());delete_watch(&mut rows,"XYZ").unwrap();
    }
}
