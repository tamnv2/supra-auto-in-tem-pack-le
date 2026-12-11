//! Pure business guards; no network or side effects.
pub fn valid_code(code: &str, min: usize) -> bool {
    (min..=50).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}
pub fn valid_so(so: &str) -> bool { valid_code(so, 5) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cartons { pub sku_count: u32, pub begin: u32, pub finish: u32, pub total: u32 }
impl Cartons {
    pub fn printable(self) -> bool {
        self.sku_count > 0 && self.begin == 1 && self.total > 0 &&
        self.finish == self.total
    }
}
pub const MAX_PRINT_BATCH:u32=100;
pub fn batch_count(total:u32)->u32{total/MAX_PRINT_BATCH+u32::from(total%MAX_PRINT_BATCH!=0)}
pub fn next_batch(total:u32,sent:u32)->Option<(u32,u32)>{
    if sent>=total||sent%MAX_PRINT_BATCH!=0{return None;}
    Some((sent+1,sent.saturating_add(MAX_PRINT_BATCH).min(total)))
}
pub fn browser_locked(manual:bool,busy:bool)->bool{manual||busy}
pub fn auto_print(cartons:Cartons, audit_complete:bool, matches:usize)->bool {
    cartons.printable() && cartons.sku_count==1 && cartons.total==1 && audit_complete && matches==0
}
pub fn correction_valid(quantity: u32, reason: &str) -> bool {
    (1..=999999).contains(&quantity) && (3..=300).contains(&reason.trim().encode_utf16().count())
}
/// A checked SKU is a reason in its own right; free text is optional only when not selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorrectionReason { pub skus:Vec<String>, pub other:Option<String> }
impl CorrectionReason {
    pub fn new<I:IntoIterator<Item=String>>(skus:I,other:Option<&str>)->Self {
        let mut seen=std::collections::HashSet::new();
        let skus=skus.into_iter().map(|s|s.trim().to_uppercase()).filter(|s|seen.insert(s.clone())).collect();
        Self{skus,other:other.map(|s|s.split_whitespace().collect::<Vec<_>>().join(" "))}
    }
    pub fn valid(&self,quantity:u32)->bool {
        (1..=999999).contains(&quantity)&&self.skus.len()<=8000&&
        self.skus.iter().all(|s|valid_code(s,1))&&
        self.other.as_ref().map_or(!self.skus.is_empty(),|s|correction_valid(quantity,s)&&!s.chars().any(char::is_control))
    }
    pub fn summary(&self)->String{self.other.clone().unwrap_or_else(||"SKU ảnh hưởng".into())}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page { pub size: u32, pub start: u32, pub end: u32, pub rows: u32, pub total: u32, pub last: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditError { Invalid, Changed, Incomplete }
#[derive(Default, Debug)]
pub struct SkuAudit { seen: u32, total: Option<u32>, pages: u32, complete: bool }
impl SkuAudit {
    pub fn accept(&mut self, p: Page) -> Result<bool, AuditError> {
        if self.complete || self.pages >= 80 || p.size != 100 || p.total == 0 ||
            p.start == 0 || p.end < p.start || p.end > p.total ||
            p.rows != p.end - p.start + 1 || p.rows > 100 ||
            self.seen.checked_add(1) != Some(p.start) { return Err(AuditError::Invalid); }
        if self.total.is_some_and(|t| t != p.total) { return Err(AuditError::Changed); }
        if p.last != (p.end == p.total) { return Err(AuditError::Incomplete); }
        self.total = Some(p.total);
        self.seen = p.end;
        self.pages += 1;
        self.complete = p.last;
        Ok(self.complete)
    }
    pub fn complete(&self) -> bool { self.complete }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Idle, Checking, Gathering, AwaitConfirm, Correcting, Dispatching, Review }
#[derive(Debug)]
pub struct Job { stage: Stage, so: Option<String>, possible_write: bool }
impl Default for Job { fn default() -> Self { Self { stage: Stage::Idle, so: None, possible_write: false } } }
impl Job {
    pub fn stage(&self) -> Stage { self.stage }
    pub fn start(&mut self, so: &str, ready: bool) -> bool {
        if self.stage != Stage::Idle || !ready || !valid_so(so) { return false; }
        self.so = Some(so.to_owned()); self.stage = Stage::Checking; true
    }
    pub fn gather(&mut self) -> bool {
        if self.stage != Stage::Checking { return false; }
        self.stage = Stage::Gathering; self.possible_write = true; true
    }
    pub fn gather_verified(&mut self) -> bool {
        if self.stage != Stage::Gathering { return false; }
        self.possible_write = false; self.stage = Stage::Checking; true
    }
    pub fn checked(&mut self, status_valid: bool, audit: &SkuAudit) -> bool {
        if self.stage != Stage::Checking || !status_valid || !audit.complete() { return false; }
        self.stage = Stage::AwaitConfirm; true
    }
    pub fn correct(&mut self, quantity: u32, reason: &str) -> bool {
        if self.stage != Stage::AwaitConfirm || !correction_valid(quantity, reason) { return false; }
        self.stage = Stage::Correcting; self.possible_write = true; true
    }
    pub fn correction_verified(&mut self, readback_and_saved: bool) -> bool {
        if self.stage != Stage::Correcting || !readback_and_saved { return false; }
        self.possible_write = false; self.stage = Stage::Checking; true
    }
    pub fn dispatch(&mut self, cartons: Cartons, status_still_valid: bool) -> bool {
        if self.stage != Stage::AwaitConfirm || !cartons.printable() || !status_still_valid { return false; }
        self.stage = Stage::Dispatching; self.possible_write = true; true
    }
    pub fn finish(&mut self, dispatch_verified: bool, history_saved: bool, ui_complete: bool) -> bool {
        if self.stage != Stage::Dispatching { return false; }
        if !(dispatch_verified && history_saved && ui_complete) { self.stage = Stage::Review; return false; }
        self.reset(); true
    }
    pub fn stop(&mut self) {
        if self.possible_write || self.stage == Stage::Review { self.stage = Stage::Review; }
        else { self.reset(); }
    }
    pub fn manual_review(&mut self, verified: bool) -> bool {
        if self.stage != Stage::Review || !verified { return false; }
        self.reset(); true
    }
    fn reset(&mut self) { *self = Self::default(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn ranges_no_overlap_or_gaps(){
        for total in [1,99,100,101,199,200,201,350,1000]{
            let(mut sent,mut count)=(0,0);
            while let Some((start,end))=next_batch(total,sent){assert_eq!(start,sent+1);assert!(end-start<100);sent=end;count+=1;}
            assert_eq!(sent,total);assert_eq!(count,batch_count(total));
        }
        assert_eq!(next_batch(0,0),None);assert_eq!(next_batch(201,99),None);
        assert_eq!(next_batch(u32::MAX,4_294_967_200),Some((4_294_967_201,u32::MAX)));
    }
    #[test]fn manual_browser_state_survives_busy(){for manual in [false,true]{assert_eq!(browser_locked(manual,false),manual);assert!(browser_locked(manual,true));assert_eq!(browser_locked(manual,false),manual);}}
    fn page() -> Page { Page { size: 100, start: 1, end: 2, rows: 2, total: 2, last: true } }
    #[test] fn one_sku_multiple_cartons_valid() {
        assert!(Cartons { sku_count:1,begin:1,finish:2,total:2 }.printable());
        assert!(Cartons { sku_count:1,begin:1,finish:1,total:1 }.printable());
        assert!(!Cartons { sku_count:2,begin:2,finish:3,total:3 }.printable());
    }
    #[test] fn auto_only_single_carton_without_warning() {
        let c=Cartons{sku_count:1,begin:1,finish:1,total:1};
        assert!(auto_print(c,true,0));assert!(!auto_print(c,true,1));assert!(!auto_print(c,false,0));
        assert!(!auto_print(Cartons{finish:2,total:2,..c},true,0));
        assert!(!auto_print(Cartons{sku_count:2,..c},true,0));
        assert!(!auto_print(Cartons{begin:2,..c},true,0));
    }
    #[test] fn checked_sku_or_explicit_other_required() {
        let sku=CorrectionReason::new(vec![" ab123 ".into(),"AB123".into()],None);
        assert_eq!(sku.skus,vec!["AB123"]);assert!(sku.valid(2));assert!(!sku.valid(0));
        assert!(!CorrectionReason::new(Vec::<String>::new(),None).valid(2));
        assert!(!CorrectionReason::new(vec!["AB123".into()],Some("  ")).valid(2));
        assert!(CorrectionReason::new(Vec::<String>::new(),Some("Lý do khác")).valid(2));
        assert!(CorrectionReason::new(vec!["AB123".into()],Some("Sai quy cách")).valid(2));
        assert!(!CorrectionReason::new(vec!["BAD SKU".into()],None).valid(2));
        assert!(!CorrectionReason::new(Vec::<String>::new(),Some(&"x".repeat(301))).valid(2));
    }
    #[test] fn incomplete_sku_blocks_confirmation() {
        let mut j=Job::default(); assert!(j.start("SO123",true));
        let mut a=SkuAudit::default(); assert!(!j.checked(true,&a));
        assert_eq!(a.accept(Page { end:1,rows:1,last:false,..page() }),Ok(false));
        assert!(!j.checked(true,&a)); assert!(a.accept(Page { start:2,end:2,rows:1,..page() }).unwrap());
        assert!(j.checked(true,&a));
    }
    #[test] fn uncertain_print_never_retries() {
        let mut j=Job::default(); let mut a=SkuAudit::default(); a.accept(page()).unwrap();
        assert!(j.start("SO123",true)); assert!(j.checked(true,&a));
        let c=Cartons {sku_count:2,begin:1,finish:3,total:3};
        assert!(j.dispatch(c,true)); assert!(!j.dispatch(c,true)); j.stop();
        assert_eq!(j.stage(),Stage::Review); assert!(!j.start("SO124",true));
        assert!(!j.manual_review(false)); assert!(j.manual_review(true));
    }
    #[test] fn correction_and_gather_require_readback() {
        let mut j=Job::default(); let mut a=SkuAudit::default(); a.accept(page()).unwrap();
        assert!(j.start("SO123",true)); assert!(j.gather()); assert!(!j.checked(true,&a));
        assert!(j.gather_verified()); assert!(j.checked(true,&a)); assert!(!j.correct(0,"abc"));
        assert!(j.correct(2,"Sai số kiện")); assert!(!j.correction_verified(false));
        j.stop(); assert_eq!(j.stage(),Stage::Review);
    }
}
