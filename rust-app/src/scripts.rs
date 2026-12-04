//! Exact browser DOM scripts migrated from v1.8.16, not desktop JavaScript UI.
//! Do not execute outside the authorized WMS context or expose raw results in logs.
pub const WORKFLOW: &str = include_str!("../wms/WmsWorkflowJs.js");
pub const EVEN: &str = include_str!("../wms/WmsTemChanJs.js");
pub const SKU: &str = include_str!("../wms/WmsSkuJs.js");
pub const HANDOVER: &str = include_str!("../wms/WmsHandoverJs.js");
pub const PRINTER: &str = include_str!("../wms/WmsPrinterSetupJs.js");
pub const RECORDER: &str = include_str!("../wms/WmsRecorderJs.js");
