//! Ordered loose packing protocol from v1.8.16. Pure state machine;
//! the adapter must execute a command once, verify its response, and only
//! advance after the matching acknowledgement. No browser or I/O here.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Step {
    SaveStart, Tote, Enter, WaitPack, SaveWmsInfo, Pack, WaitCount,
    Count, Update, WaitUpdateConfirm, YesUpdate, WaitPacked, SavePrintReady,
    OpenPrint, SavePrintRequest, WaitPrintDialog, PrintLabel, SaveLabelRequest,
    WaitPrintClosed, Finish, WaitFinishConfirm, YesFinish, WaitOutboundSlip,
    NoOutboundSlip, SaveFinishConfirmed, WaitReturn, SaveFinal, Complete, Recovery
}
#[derive(Default,Clone,Debug)]
pub struct Peek {
    pub ready:bool,pub tote_count:u32,pub pack_count:u32,pub qty_count:u32,
    pub update_count:u32,pub yes_count:u32,pub dialog_count:u32,pub print_count:u32,
    pub finish_count:u32,pub print_label_count:u32,pub no_count:u32,
    pub outbound_slip_prompt:bool,pub so:String,pub delivery:String,
}
impl Step {
    pub fn checkpoint(self)->Option<&'static str>{
        Some(match self {
            Self::SaveStart=>"START",Self::SaveWmsInfo=>"WMS_INFO",
            Self::SavePrintReady=>"PRINT_READY",Self::SavePrintRequest=>"PRINT_REQUEST",
            Self::SaveLabelRequest=>"LABEL_REQUEST",Self::SaveFinishConfirmed=>"FINISH_CONFIRMED",
            Self::SaveFinal=>"FINAL",_=>return None})
    }
    pub fn action(self)->Option<&'static str>{
        Some(match self {
            Self::Tote=>"TOTE",Self::Enter=>"ENTER",Self::Pack=>"PACK",Self::Count=>"COUNT",
            Self::Update=>"UPDATE",Self::YesUpdate|Self::YesFinish=>"YES",
            Self::OpenPrint=>"PRINT",Self::PrintLabel=>"PRINT_LABEL",Self::Finish=>"FINISH",
            Self::NoOutboundSlip=>"NO",_=>return None})
    }
    pub fn wait_seconds(self)->Option<u64>{
        Some(match self {
            Self::WaitPack|Self::WaitPacked=>30,Self::WaitCount|Self::WaitUpdateConfirm|
            Self::WaitPrintDialog|Self::WaitFinishConfirm|Self::WaitOutboundSlip=>20,
            Self::WaitPrintClosed=>25,Self::WaitReturn=>35,_=>return None})
    }
    pub fn matches(self,p:&Peek)->bool{
        match self{
            Self::WaitPack=>p.pack_count==1,
            Self::WaitCount=>p.qty_count==1&&p.update_count==1,
            Self::WaitUpdateConfirm|Self::WaitFinishConfirm=>p.yes_count==1&&p.dialog_count==1,
            Self::WaitPacked=>p.print_count==1&&p.finish_count==1&&p.dialog_count==0,
            Self::WaitPrintDialog=>p.print_label_count==1&&p.dialog_count==1,
            Self::WaitPrintClosed=>p.print_label_count==0&&p.dialog_count==0&&p.finish_count==1,
            Self::WaitOutboundSlip=>p.no_count==1&&p.dialog_count==1&&p.outbound_slip_prompt,
            Self::WaitReturn=>p.ready&&p.tote_count==1&&p.dialog_count==0,
            _=>false
        }
    }
    fn next(self)->Self{
        use Step::*;
        match self{
            SaveStart=>Tote,Tote=>Enter,Enter=>WaitPack,WaitPack=>SaveWmsInfo,
            SaveWmsInfo=>Pack,Pack=>WaitCount,WaitCount=>Count,Count=>Update,
            Update=>WaitUpdateConfirm,WaitUpdateConfirm=>YesUpdate,YesUpdate=>WaitPacked,
            WaitPacked=>SavePrintReady,SavePrintReady=>OpenPrint,OpenPrint=>SavePrintRequest,
            SavePrintRequest=>WaitPrintDialog,WaitPrintDialog=>PrintLabel,PrintLabel=>SaveLabelRequest,
            SaveLabelRequest=>WaitPrintClosed,WaitPrintClosed=>Finish,Finish=>WaitFinishConfirm,
            WaitFinishConfirm=>YesFinish,YesFinish=>WaitOutboundSlip,WaitOutboundSlip=>NoOutboundSlip,
            NoOutboundSlip=>SaveFinishConfirmed,SaveFinishConfirmed=>WaitReturn,WaitReturn=>SaveFinal,
            SaveFinal=>Complete,Complete=>Complete,Recovery=>Recovery
        }
    }
}
#[derive(Debug)]
pub struct Protocol{step:Step,issued:bool,stable:u8}
impl Default for Protocol{fn default()->Self{Self{step:Step::SaveStart,issued:false,stable:0}}}
impl Protocol{
    pub fn step(&self)->Step{self.step}
    fn advance(&mut self){self.step=self.step.next();self.issued=false;self.stable=0;}
    pub fn stop(&mut self){self.step=Step::Recovery;self.issued=false;self.stable=0;}
    /// Returns the exact command at most once. Timeout/unknown result must stop.
    pub fn issue(&mut self)->Option<Step>{
        if self.issued || (self.step.action().is_none()&&self.step.checkpoint().is_none()){return None;}
        self.issued=true;Some(self.step)
    }
    pub fn acknowledge(&mut self,step:Step,ok:bool)->bool{
        if !self.issued||self.step!=step{return false;}
        if !ok{self.stop();return false;}
        self.advance();true
    }
    /// Require two consecutive valid observations; adapter owns deadline and cadence.
    pub fn observe(&mut self,peek:&Peek)->bool{
        if self.step.wait_seconds().is_none(){return false;}
        if !self.step.matches(peek){self.stable=0;return false;}
        self.stable+=1;
        if self.stable>=2{self.advance();return true;}
        false
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn no_action_until_durable_start_and_no_reissue(){
        let mut p=Protocol::default();
        assert_eq!(p.issue(),Some(Step::SaveStart));assert_eq!(p.issue(),None);
        assert!(p.acknowledge(Step::SaveStart,true));
        assert_eq!(p.issue(),Some(Step::Tote));assert_eq!(p.issue(),None);
        assert!(!p.acknowledge(Step::Tote,false));assert_eq!(p.step(),Step::Recovery);
        assert_eq!(p.issue(),None);
    }
    #[test]
    fn correct_dialog_context_and_stability(){
        let mut p=Protocol{step:Step::WaitOutboundSlip,issued:false,stable:0};
        let mut x=Peek{no_count:1,dialog_count:1,..Default::default()};
        assert!(!p.observe(&x));x.outbound_slip_prompt=true;
        assert!(!p.observe(&x));assert!(p.observe(&x));
        assert_eq!(p.issue(),Some(Step::NoOutboundSlip));
    }
    #[test]
    fn print_command_is_one_shot(){
        let mut p=Protocol{step:Step::PrintLabel,issued:false,stable:0};
        assert_eq!(p.issue(),Some(Step::PrintLabel));assert_eq!(p.issue(),None);
        p.stop();assert_eq!(p.issue(),None);
    }
}
