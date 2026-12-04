//! Compatible JSONL models and durable local journal operations.
//! Callers must serialize access on a storage worker and must not run old and
//! new applications against the same profile simultaneously.
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::{HashMap, HashSet}, fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write}, path::{Path, PathBuf}};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct HistoryRow {
    pub date: String,
    pub start: String,
    pub end: String,
    pub seconds: i64,
    pub person: String,
    #[serde(rename="SO")] pub so: String,
    #[serde(rename="DO")] pub delivery: String,
    pub result: String,
    #[serde(default)] pub attempt_id: String,
    #[serde(default)] pub phase: String,
    #[serde(default)] pub sku_count: Option<i32>,
    #[serde(default)] pub parcel_count: Option<i32>,
    #[serde(default)] pub pcs: Option<i32>,
    #[serde(default)] pub points: Option<serde_json::Number>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all="PascalCase")]
pub struct EvenPrintEntry {
    pub confirmed_at: String,
    #[serde(rename="SO")] pub so: String,
    pub cartons: i32,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all="PascalCase")]
pub struct CartonCorrection {
    pub id: String,
    #[serde(rename="SO")] pub so: String,
    pub corrected_at: String,
    pub before_count: String,
    pub after_count: i32,
    pub reason: String,
}
#[derive(Debug, Default)]
pub struct HistoryRead {
    pub rows: Vec<HistoryRow>,
    pub read_failed: bool,
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "INVALID_LOCAL_RECORD")
}
pub fn date(value: &str) -> Option<NaiveDate> {
    ["%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y", "%Y-%m-%d", "%Y/%m/%d", "%Y.%m.%d"]
        .iter().find_map(|f| NaiveDate::parse_from_str(value, f).ok()
            .filter(|d| d.format(f).to_string() == value))
}
pub fn timestamp(value: &str) -> Option<NaiveDateTime> {
    // .NET local timestamps may have an explicit UTC offset; keep wall time.
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f").ok()
        .or_else(|| chrono::DateTime::parse_from_rfc3339(value).ok().map(|d| d.naive_local()))
}
fn lines(path: &Path) -> io::Result<Option<io::Lines<BufReader<File>>>> {
    match File::open(path) {
        Ok(f) => Ok(Some(BufReader::new(f).lines())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn append<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value).map_err(|_| invalid())?;
    bytes.push(b'\n');
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(&bytes)?;
    f.sync_all()
}
fn strict_rows<T: DeserializeOwned>(path: &Path) -> io::Result<Vec<T>> {
    let mut result = Vec::new();
    if let Some(lines) = lines(path)? {
        for line in lines {
            let line = line?;
            if line.trim().is_empty() { continue; }
            result.push(serde_json::from_str(&line).map_err(|_| invalid())?);
        }
    }
    Ok(result)
}
fn strict_so(so: &str) -> bool {
    (5..=50).contains(&so.len()) && so.bytes().all(|b| b.is_ascii_uppercase()
        || b.is_ascii_digit() || b == b'_' || b == b'-')
}
fn valid_range(from: Option<NaiveDate>, to: Option<NaiveDate>) -> io::Result<()> {
    if matches!((from,to), (Some(f),Some(t)) if f > t) { Err(invalid()) } else { Ok(()) }
}
fn in_range(d: Option<NaiveDate>, from: Option<NaiveDate>, to: Option<NaiveDate>) -> bool {
    match d {
        None => from.is_none() && to.is_none(),
        Some(d) => from.map_or(true, |f| d >= f) && to.map_or(true, |t| d <= t)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter { All, Completed, Incomplete }
pub fn completed(r: &HistoryRow) -> bool { r.result == "UI_WORKFLOW_COMPLETE" }
pub fn result_label(r: &str) -> &str {
    match r {
        "UI_WORKFLOW_COMPLETE" => "Đã hoàn tất quy trình trên WMS",
        "UNCERTAIN_CHECK_WMS" => "Chưa hoàn tất - cần kiểm tra WMS",
        "OPERATOR_CANCELLED" => "Đã dừng thủ công",
        "PROCESSING" => "Đang xử lý",
        "IN_PROGRESS" => "Đang xử lý - chờ hoàn tất",
        _ if r.trim().is_empty() => "Chưa xác định",
        _ => r
    }
}

pub struct LocalJournal { root: PathBuf }
impl LocalJournal {
    /// Explicit root permits isolated tests; production passes the existing LocalAppData root.
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }
    pub fn history(&self) -> HistoryRead {
        let mut out = HistoryRead::default();
        let mut by_attempt = HashMap::<String,usize>::new();
        match lines(&self.root.join("history.jsonl")) {
            Err(_) => out.read_failed = true,
            Ok(None) => {},
            Ok(Some(lines)) => for line in lines {
                let line = match line { Ok(x) => x, Err(_) => { out.read_failed=true; break; } };
                if line.trim().is_empty() { continue; }
                let mut row: HistoryRow = match serde_json::from_str(&line) {
                    Ok(r) => r, Err(_) => { out.read_failed=true; continue; }
                };
                if let Some(d) = date(&row.date) { row.date=d.format("%d/%m/%Y").to_string(); }
                else { out.read_failed=true; }
                if !row.attempt_id.is_empty() {
                    if let Some(&idx)=by_attempt.get(&row.attempt_id) { out.rows[idx]=row; continue; }
                    by_attempt.insert(row.attempt_id.clone(),out.rows.len());
                }
                out.rows.push(row);
            }
        }
        out
    }
    pub fn filter_history(&self, from: Option<NaiveDate>, to: Option<NaiveDate>, filter: Filter)
        -> io::Result<HistoryRead> {
        valid_range(from,to)?;
        let mut result=self.history();
        result.rows.retain(|r| in_range(date(&r.date),from,to) &&
            match filter { Filter::All=>true, Filter::Completed=>completed(r), Filter::Incomplete=>!completed(r) });
        Ok(result)
    }
    pub fn append_history(&mut self, row: &HistoryRow, phase: &str) -> io::Result<()> {
        append(&self.root.join("history.jsonl"),row)?;
        if phase=="START" || phase=="FINAL" {
            let visible=self.history().rows.into_iter().any(|saved|
                !row.attempt_id.is_empty() && saved.attempt_id==row.attempt_id &&
                saved.phase==row.phase && saved.date==row.date && saved.so==row.so &&
                saved.delivery==row.delivery && saved.result==row.result);
            if !visible { return Err(invalid()); }
        }
        Ok(())
    }
    pub fn print_history_path(&self) -> PathBuf { self.root.join("PrintHistory") }
    fn print_path(&self, day: NaiveDate) -> PathBuf {
        self.print_history_path().join(format!("{}.jsonl",day.format("%Y-%m-%d")))
    }
    pub fn append_print(&mut self, r: &EvenPrintEntry) -> io::Result<()> {
        let t=timestamp(&r.confirmed_at).ok_or_else(invalid)?;
        if t.date().year_ce().1==1 && t.date().format("%Y-%m-%d").to_string()=="0001-01-01"
            && t.time()==chrono::NaiveTime::MIN { return Err(invalid()); }
        if !strict_so(&r.so) || r.cartons<1 { return Err(invalid()); }
        fs::create_dir_all(self.print_history_path())?;
        append(&self.print_path(t.date()),r)
    }
    pub fn prints_for_day(&self, day: NaiveDate) -> io::Result<Vec<EvenPrintEntry>> {
        let mut rows:Vec<EvenPrintEntry>=strict_rows(&self.print_path(day))?;
        if rows.iter().any(|r| !strict_so(&r.so) || r.cartons<1 ||
            timestamp(&r.confirmed_at).map(|t| t.date())!=Some(day)) { return Err(invalid()); }
        rows.sort_by_key(|r| timestamp(&r.confirmed_at));
        Ok(rows)
    }
    pub fn append_correction(&mut self, r: &CartonCorrection) -> io::Result<()> {
        if r.id.trim().is_empty() || !strict_so(&r.so) || r.before_count.trim().is_empty()
            || r.before_count.encode_utf16().count()>40 || r.before_count.chars().any(char::is_control)
            || !(1..=999999).contains(&r.after_count) || r.reason.trim().is_empty()
            || r.reason.encode_utf16().count()>300 || timestamp(&r.corrected_at).is_none() { return Err(invalid()); }
        let path=self.root.join("carton-corrections.jsonl");
        append(&path,r)?;
        let exists=lines(&path)?.into_iter().flatten().filter_map(Result::ok)
            .filter_map(|x|serde_json::from_str::<CartonCorrection>(&x).ok())
            .any(|s|s.id==r.id && s.so==r.so && s.after_count==r.after_count && s.reason==r.reason);
        if exists { Ok(()) } else { Err(invalid()) }
    }
    pub fn corrections(&self, from: Option<NaiveDate>, to: Option<NaiveDate>) -> io::Result<Vec<CartonCorrection>> {
        valid_range(from,to)?;
        let mut seen=HashSet::new();
        let mut result=Vec::new();
        for r in strict_rows::<CartonCorrection>(&self.root.join("carton-corrections.jsonl"))? {
            let t=timestamp(&r.corrected_at).ok_or_else(invalid)?;
            if r.id.trim().is_empty() || !strict_so(&r.so) || !(1..=999999).contains(&r.after_count)
                || r.reason.trim().is_empty() { return Err(invalid()); }
            if seen.insert(r.id.clone()) && in_range(Some(t.date()),from,to) { result.push(r); }
        }
        Ok(result)
    }
}
use chrono::Datelike;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime,UNIX_EPOCH};
    struct Temp(PathBuf);
    impl Temp {
        fn new()->Self {
            let p=std::env::temp_dir().join(format!("wms-rust-test-{}-{}",std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&p).unwrap(); Self(p)
        }
    }
    impl Drop for Temp { fn drop(&mut self){ let _=fs::remove_dir_all(&self.0); } }
    #[test]
    fn history_legacy_checkpoint_and_bad_line() {
        let t=Temp::new(); let mut j=LocalJournal::open(t.0.clone()).unwrap();
        let mut r=HistoryRow{date:"04/12/2026".into(),attempt_id:"A".into(),
            phase:"START".into(),result:"PROCESSING".into(),..Default::default()};
        j.append_history(&r,"START").unwrap();
        r.phase="FINAL".into();r.result="UI_WORKFLOW_COMPLETE".into();
        j.append_history(&r,"FINAL").unwrap();
        let mut legacy=r.clone();legacy.attempt_id.clear();legacy.date="2026.12.04".into();
        j.append_history(&legacy,"OTHER").unwrap();
        OpenOptions::new().append(true).open(t.0.join("history.jsonl")).unwrap().write_all(b"bad\n").unwrap();
        let x=j.filter_history(date("04-12-2026"),date("04/12/2026"),Filter::Completed).unwrap();
        assert!(x.read_failed);assert_eq!(x.rows.len(),2);assert_eq!(x.rows[0].phase,"FINAL");
        assert_eq!(x.rows[1].date,"04/12/2026");assert!(x.rows[1].points.is_none());
    }
    #[test]
    fn repeat_prints_preserved_and_dates_sorted() {
        let t=Temp::new();let mut j=LocalJournal::open(t.0.clone()).unwrap();
        let mut r=EvenPrintEntry{confirmed_at:"2026-12-04T10:15:03.1234567+07:00".into(),so:"SO_123".into(),cartons:3};
        j.append_print(&r).unwrap();r.confirmed_at="2026-12-04T09:12:01".into();j.append_print(&r).unwrap();
        let rows=j.prints_for_day(date("04/12/2026").unwrap()).unwrap();
        assert_eq!(rows.len(),2);assert_eq!(rows[0],r);
        r.cartons=0;assert!(j.append_print(&r).is_err());
    }
    #[test]
    fn original_dotnet_field_names() {
        let r:HistoryRow=serde_json::from_str(r#"{"Date":"04/12/2026","Start":"07:00:00","End":"07:00:02","Seconds":2,"Person":"Test","SO":"SO_123","DO":"DO_123","Result":"UI_WORKFLOW_COMPLETE"}"#).unwrap();
        assert_eq!(r.so,"SO_123");assert!(r.points.is_none());assert!(r.attempt_id.is_empty());
        assert_eq!(serde_json::to_value(r).unwrap()["DO"],"DO_123");
    }
}
