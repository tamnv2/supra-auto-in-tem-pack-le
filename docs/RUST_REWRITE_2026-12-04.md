# Rust rewrite — 2026-12-04

Owner request: rewrite the desktop app in Rust while preserving all business workflows, functions and rules. Baseline v1.8.16, commit bb32a50b2c8e250e705eb3d84e787b19c38191d4. Do not merge or release until parity, CI and field checks are complete. The existing C# app remains the working baseline. This branch is a development candidate, not an installable app.

## Architecture decision
- Native Windows UI via Rust Windows bindings; do not use Electron, Tauri UI, C# subprocess or .NET. Use Win32 controls and buffered painting where appropriate. WebView2 remains the browser runtime and retains existing browser DOM scripts; no JavaScript desktop UI. Reuse the browser's approved login and profile settings; do not inspect authentication data.
- Keep WebView2 COM objects and UI on their required STA threads; asynchronous browser callbacks, cancellation, mode generations, and bounded background work for exports/storage. No blocking I/O on UI thread. Preserve browser surfaces required by both operation modes and the SKU scan; do not recreate browser on every tab switch. Never collapse to one view if that breaks parallel SKU reads or existing print routes.
- Keep per-user storage root, formats, nullable data, existing history timestamps, Excel column order, and diagnostics privacy. Compare Rust XLSX exports against v1.8.16. No cloud or new external service. Manual ZIP/EXE delivery and HKCU opt-in startup unchanged.
- Preserve one active business operation, fail-closed selectors, correct dialog context, exact readback, one-shot printing, uncertainty/manual recovery. No shortcut of WMS validation for speed.

## Parity checklist
| Existing source | Required parity | Status |
|---|---|---|
| MainForm, Program, dialogs | both modes, startup choice, scans/Enter, personnel, layout, focus, mode switch, cancel, ready gates, about, browser visibility | pending |
| WmsBrowser, WmsWorkflowJs, WmsPrinterCoordinator, WmsPrinterSetupJs | WebView2 lifecycle, profiles, login, setup, printer routing, WMS packing, error handling | pending |
| TemChanPanel, WmsTemChanJs, WmsHandoverJs | even label, carton confirmation, correction with reason and readback, one-shot print and uncertainty | partial pure validation only |
| WmsSkuJs, SkuWatchPanel, SkuWatchStore | all-page scan, parallel reads, warning before confirmation, product names, CRUD and persistence | partial pure name learning only |
| EvenPrintPanel, EvenPrintStore | local daily print history, exact confirmation timestamp, SO, carton count, repeated prints, XLSX, open folder | pending |
| LocalStore, DailyProduction | append-only attempt checkpoints, legacy dates, staff, production statistics, correction audit, diagnostics ZIP and verified purge | pending |
| WmsActionRecorder, WmsRecorderJs, recorder utility | explicit opt-in recorder, redaction and export, standalone utility migration if included in distribution | pending |
| AutoStartManager, build workflow, StartupSmoke | standard user, privacy, startup, Windows EXE build and smoke, original tests and migration parity | pending |

## First migration slice
rust-app is a Rust library only. Pure carton/print readback gates and SKU name matching, with synthetic tests. No browser adapter, UI or file operations yet. ASCII normalization is used for validated ASCII business codes; compare Unicode edge behavior against .NET invariant casing before parity approval. Additional prerequisite checks in the pure gate must be checked against real browser snapshots. The library never dispatches print and cannot be used as an EXE.

## Verification and release gates
1. Pin and audit Rust dependencies and Cargo.lock; preserve old regression tests and add Rust equivalent tests with synthetic fixtures.
2. Windows compilation, tests, installer-free EXE, legacy data compatibility, export parity, high DPI, keyboard focus, mode transitions, browser profile behavior, stale callbacks, readback, correction and print uncertainty.
3. Measure startup, input-to-paint latency, memory of app and browser separately, scan-to-confirmation and XLSX time against baseline on the same workstation and same WMS conditions. No artificial removal of validation waits.
4. Owner field test on authorized Windows/WMS/printer. CI success cannot establish WMS or physical print success. Only then request release approval.
