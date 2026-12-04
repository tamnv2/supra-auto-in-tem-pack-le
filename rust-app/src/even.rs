//! Pure validation extracted from TemChanPanel.RunAsync in v1.8.16.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CartonSnapshot {
    pub ok: bool,
    pub status_valid: bool,
    pub sku_known: bool,
    pub sku_count: i32,
    pub dialog_open: bool,
    pub range_valid: bool,
    pub full_range: bool,
    pub begin: i32,
    pub finish: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    NotReady,
    SkuAuditFailed,
    ProductNameSaveFailed,
    ReviewOrCorrect,
    ApproveEnabled,
}

/// The UI must wait for the SKU scan and its name-save outcome before opening
/// the confirmation dialog, even when there are no watched SKU matches.
pub fn confirmation(
    p: &CartonSnapshot,
    sku_audit_ok: bool,
    sku_total_rows: usize,
    names_saved: bool,
) -> Confirmation {
    if !p.ok || !p.status_valid || !p.sku_known || p.sku_count < 1 || !p.dialog_open {
        return Confirmation::NotReady;
    }
    if !sku_audit_ok || sku_total_rows == 0 {
        return Confirmation::SkuAuditFailed;
    }
    if !names_saved {
        return Confirmation::ProductNameSaveFailed;
    }
    let one_sku_ok = p.sku_count != 1 || (p.total == 1 && p.finish == 1);
    if p.range_valid && p.full_range && one_sku_ok {
        Confirmation::ApproveEnabled
    } else {
        Confirmation::ReviewOrCorrect
    }
}

/// Called immediately before the single non-idempotent print dispatch.
/// Authorization remains a separate caller responsibility; this is readback only.
pub fn print_readback_matches(
    approved: &CartonSnapshot,
    current: &CartonSnapshot,
    printer_ready: bool,
) -> bool {
    printer_ready
        && current.ok
        && current.status_valid
        && current.sku_known
        && current.sku_count == approved.sku_count
        && current.dialog_open
        && current.range_valid
        && current.full_range
        && current.begin == approved.begin
        && current.finish == approved.finish
        && current.total == approved.total
}

/// Validate WMS readback after correction, before recording and reconsidering print.
pub fn correction_verified(p: &CartonSnapshot, expected: i32) -> bool {
    p.range_valid && p.total == expected && p.finish == expected && p.begin == 1
}

pub fn valid_so(code: &str) -> bool {
    let code = code.trim().to_ascii_uppercase();
    (5..=50).contains(&code.len())
        && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> CartonSnapshot {
        CartonSnapshot { ok: true, status_valid: true, sku_known: true, sku_count: 2,
            dialog_open: true, range_valid: true, full_range: true, begin: 1, finish: 3, total: 3 }
    }
    #[test]
    fn no_confirmation_before_sku_success_even_with_no_matches() {
        assert_eq!(confirmation(&ready(), false, 2, true), Confirmation::SkuAuditFailed);
        assert_eq!(confirmation(&ready(), true, 0, true), Confirmation::SkuAuditFailed);
        assert_eq!(confirmation(&ready(), true, 2, false), Confirmation::ProductNameSaveFailed);
        assert_eq!(confirmation(&ready(), true, 2, true), Confirmation::ApproveEnabled);
    }
    #[test]
    fn one_sku_requires_one_carton_and_full_range() {
        let mut p = ready();
        p.sku_count = 1;
        assert_eq!(confirmation(&p, true, 1, true), Confirmation::ReviewOrCorrect);
        p.total = 1; p.finish = 1;
        assert_eq!(confirmation(&p, true, 1, true), Confirmation::ApproveEnabled);
        p.full_range = false;
        assert_eq!(confirmation(&p, true, 1, true), Confirmation::ReviewOrCorrect);
    }
    #[test]
    fn recheck_changed_quantity_or_session() {
        let p = ready();
        assert!(print_readback_matches(&p, &p, true));
        assert!(!print_readback_matches(&p, &p, false));
        let mut changed = p; changed.finish = 4;
        assert!(!print_readback_matches(&p, &changed, true));
        changed = p; changed.sku_count = 3;
        assert!(!print_readback_matches(&p, &changed, true));
        changed = p; changed.dialog_open = false;
        assert!(!print_readback_matches(&p, &changed, true));
    }
    #[test]
    fn correction_needs_exact_wms_quantity() {
        let p = ready();
        assert!(correction_verified(&p, 3));
        assert!(!correction_verified(&p, 4));
        let mut changed = p; changed.begin = 2;
        assert!(!correction_verified(&changed, 3));
    }
    #[test]
    fn so_format() {
        assert!(valid_so(" so_123 "));
        assert!(!valid_so("1234"));
        assert!(!valid_so("SO 123"));
    }
}
