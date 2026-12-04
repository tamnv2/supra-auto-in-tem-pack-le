//! Statistics from deduplicated business history only.
use crate::journal::{HistoryRow,completed};
use rust_decimal::Decimal;
use std::{collections::{BTreeMap,HashSet},str::FromStr};

#[derive(Debug,Default,PartialEq,Eq)]
pub struct Summary {
    pub attempts:usize,pub completed:usize,pub unique_do:usize,pub needs_review:usize,
    pub processing_seconds:i64,pub median_seconds:Option<i64>,
    pub points:Option<Decimal>,pub scored_attempts:usize,
    pub first_start:String,pub last_end:String,
}
fn valid_clock(s:&str)->bool {
    chrono::NaiveTime::parse_from_str(s,"%H:%M:%S").ok()
        .map_or(false,|t|t.format("%H:%M:%S").to_string()==s)
}
fn median(mut v:Vec<i64>)->Option<i64> {
    v.retain(|x|*x>=0);v.sort_unstable();let n=v.len();
    if n==0{return None;}
    if n%2==1{return Some(v[n/2]);}
    // .NET Math.Round midpoint-to-even.
    let sum=i128::from(v[n/2-1])+i128::from(v[n/2]);let half=sum/2;
    Some((half+if sum%2==1 && half%2==1{1}else{0}) as i64)
}
pub fn summarize(rows:&[&HistoryRow])->Result<Summary,&'static str>{
    let good:Vec<_>=rows.iter().copied().filter(|r|completed(r)).collect();
    let distinct:HashSet<_>=good.iter().filter(|r|!r.delivery.trim().is_empty())
        .map(|r|r.delivery.to_uppercase()).collect();
    let mut points=None;
    let mut scored=0;
    let mut seconds=0i64;
    for r in &good {
        seconds=seconds.checked_add(r.seconds.max(0)).ok_or("SECONDS_OVERFLOW")?;
        if let Some(n)=&r.points {
            let value=Decimal::from_str(&n.to_string()).map_err(|_|"INVALID_POINTS")?;
            points=Some(points.unwrap_or(Decimal::ZERO).checked_add(value).ok_or("POINTS_OVERFLOW")?);
            scored+=1;
        }
    }
    Ok(Summary{attempts:rows.len(),completed:good.len(),unique_do:distinct.len(),
        needs_review:rows.len()-good.len(),processing_seconds:seconds,
        median_seconds:median(good.iter().map(|r|r.seconds).collect()),points,scored_attempts:scored,
        first_start:rows.iter().map(|r|r.start.as_str()).filter(|s|valid_clock(s)).min().unwrap_or("—").into(),
        last_end:rows.iter().map(|r|r.end.as_str()).filter(|s|valid_clock(s)).max().unwrap_or("—").into()})
}
pub fn by_person(rows:&[HistoryRow])->Result<Vec<(String,Summary)>,&'static str>{
    let mut groups:BTreeMap<String,(String,Vec<&HistoryRow>)>=BTreeMap::new();
    for r in rows {
        let name=r.person.trim();if name.is_empty(){continue;}
        groups.entry(name.to_uppercase()).or_insert_with(||(name.into(),Vec::new())).1.push(r);
    }
    groups.into_values().map(|(name,rows)|Ok((name,summarize(&rows)?))).collect()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn completed_dedup_and_nullable_points(){
        let a=HistoryRow{person:"Test".into(),delivery:"D1".into(),seconds:2,result:"UI_WORKFLOW_COMPLETE".into(),..Default::default()};
        let b=HistoryRow{person:"test".into(),delivery:"d1".into(),seconds:3,points:Some("1.25".parse().unwrap()),..a.clone()};
        let c=HistoryRow{result:"PROCESSING".into(),seconds:100,..a.clone()};
        let x=summarize(&[&a,&b,&c]).unwrap();
        assert_eq!((x.attempts,x.completed,x.unique_do,x.needs_review,x.processing_seconds),(3,2,1,1,5));
        assert_eq!(x.median_seconds,Some(2));assert_eq!(x.points.unwrap().to_string(),"1.25");
        assert!(summarize(&[&a]).unwrap().points.is_none());
        assert_eq!(by_person(&[a,b,c]).unwrap().len(),1);
    }
}
