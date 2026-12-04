//! Local preference files compatible with v1.8.16.
//! Use only from the serialized storage owner. No authentication data.
use crate::{journal::timestamp,sku};
use serde::{Deserialize,Serialize,de::DeserializeOwned};
use std::{collections::HashSet,fs::{self,OpenOptions},io::{self,Write},path::{Path,PathBuf}};

fn invalid()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"INVALID_LOCAL_PREFERENCE")}
fn read<T:DeserializeOwned+Default>(path:&Path)->io::Result<T>{
    match fs::read(path) {
        Ok(data)=>serde_json::from_slice(data.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&data))
            .map_err(|_|invalid()),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(T::default()),
        Err(e)=>Err(e),
    }
}
fn replace<T:Serialize>(path:&Path,value:&T)->io::Result<()>{
    let tmp=path.with_extension("json.tmp");
    let data=serde_json::to_vec_pretty(value).map_err(|_|invalid())?;
    // No truncation of an abandoned temp file: surface the error.
    let mut file=OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result=(||{file.write_all(&data)?;file.sync_all()?;drop(file);fs::rename(&tmp,path)})();
    if result.is_err(){let _=fs::remove_file(&tmp);}
    result
}
pub fn valid_name(s:&str)->bool{
    !s.trim().is_empty() && s.encode_utf16().count()<=70 && !s.chars().any(char::is_control)
}
fn unique_names(names:impl IntoIterator<Item=String>,trim:bool)->Vec<String>{
    let mut seen=HashSet::new();
    names.into_iter().map(|s|if trim{s.trim().to_owned()}else{s})
        .filter(|s|valid_name(s) && seen.insert(s.to_uppercase())).collect()
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="PascalCase")]
pub struct WatchItem {
    #[serde(rename="SKU")] pub sku:String,
    pub added_at:String,
    pub updated_at:String,
    #[serde(default)] pub product_name:String,
}
pub struct Preferences{root:PathBuf}
impl Preferences{
    pub fn open(root:PathBuf)->io::Result<Self>{fs::create_dir_all(&root)?;Ok(Self{root})}
    pub fn people(&self)->io::Result<Vec<String>>{
        Ok(unique_names(read::<Vec<String>>(&self.root.join("people.json"))?,false))
    }
    pub fn save_people(&mut self,names:Vec<String>)->io::Result<()>{
        replace(&self.root.join("people.json"),&unique_names(names,true))
    }
    pub fn watch_items(&self)->io::Result<Vec<WatchItem>>{
        let mut items:Vec<WatchItem>=read(&self.root.join("sku-watch.json"))?;
        let mut seen=HashSet::new();
        if items.iter().any(|i|!sku::valid(&i.sku)||!seen.insert(sku::normalize(&i.sku))
            ||timestamp(&i.added_at).is_none()||timestamp(&i.updated_at).is_none()){
            return Err(invalid());
        }
        items.sort_by_key(|i|timestamp(&i.added_at));Ok(items)
    }
    fn write_watch(&self,items:&[WatchItem])->io::Result<()>{
        replace(&self.root.join("sku-watch.json"),&items)
    }
    pub fn add_watch(&mut self,code:&str,now:&str)->io::Result<()>{
        let code=sku::normalize(code);let mut items=self.watch_items()?;
        if !sku::valid(&code)||timestamp(now).is_none()||items.iter().any(|i|sku::normalize(&i.sku)==code){
            return Err(invalid());
        }
        items.push(WatchItem{sku:code,added_at:now.into(),updated_at:now.into(),product_name:String::new()});
        self.write_watch(&items)
    }
    pub fn edit_watch(&mut self,original:&str,replacement:&str,now:&str)->io::Result<()>{
        let original=sku::normalize(original);let code=sku::normalize(replacement);
        if !sku::valid(&code)||timestamp(now).is_none(){return Err(invalid());}
        let mut items=self.watch_items()?;
        let idx=items.iter().position(|i|sku::normalize(&i.sku)==original).ok_or_else(invalid)?;
        if items.iter().enumerate().any(|(n,i)|n!=idx&&sku::normalize(&i.sku)==code){return Err(invalid());}
        if original==code{return Ok(());}
        items[idx].sku=code;items[idx].product_name.clear();items[idx].updated_at=now.into();
        self.write_watch(&items)
    }
    pub fn delete_watch(&mut self,code:&str)->io::Result<()>{
        let mut items=self.watch_items()?;let before=items.len();
        items.retain(|i|sku::normalize(&i.sku)!=sku::normalize(code));
        if items.len()==before{return Err(invalid());}
        self.write_watch(&items)
    }
    pub fn learn_watch_names<'a>(&mut self,matches:impl IntoIterator<Item=(&'a str,&'a str)>,now:&str)->io::Result<bool>{
        if timestamp(now).is_none(){return Err(invalid());}
        let mut items=self.watch_items()?;
        let names=sku::learned_names(items.iter().map(|i|i.sku.as_str()),matches);
        let mut changed=false;
        for i in &mut items {
            if let Some(name)=names.get(&sku::normalize(&i.sku)){
                if i.product_name!=*name{i.product_name=name.clone();i.updated_at=now.into();changed=true;}
            }
        }
        if changed{self.write_watch(&items)?;}
        Ok(changed)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn existing_formats_and_crud(){
        let root=std::env::temp_dir().join(format!("wms-prefs-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut p=Preferences::open(root.clone()).unwrap();
        p.save_people(vec![" Test ".into(),"test".into(),"".into()]).unwrap();
        assert_eq!(p.people().unwrap(),vec!["Test"]);
        let now="2026-12-04T07:00:00";
        p.add_watch("sku01",now).unwrap();assert!(p.add_watch("SKU01",now).is_err());
        assert!(p.learn_watch_names([("sku01","Sample")],now).unwrap());
        assert!(!p.learn_watch_names([("sku01","Sample")],now).unwrap());
        assert_eq!(p.watch_items().unwrap()[0].product_name,"Sample");
        p.edit_watch("sku01","SKU02",now).unwrap();
        assert!(p.watch_items().unwrap()[0].product_name.is_empty());
        p.delete_watch("SKU02").unwrap();assert!(p.watch_items().unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
