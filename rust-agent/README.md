# Hỗ trợ nghiệp vụ hàng chẵn — 2.0.0 (migration work in progress)

Phát triển hệ thống - tamnv2 Pick Pack 1291

Owner approved 2026-12-06. Baseline v1.8.20, commit ea4fd0028afc38ca90c7a524cb19e8cc9a05a3a3. The existing production C# app is untouched. This directory is a Rust library foundation, NOT an executable, candidate or release.

Implemented for this checkpoint: pure SO/carton gates, SKU pagination completeness, no replay state transitions, compatible local business record serialization/read/append and watch-list in-memory operations, four baseline WMS DOM scripts extracted without recorder, Rust-only Windows core CI. No credential values, private contract, user data or logs added.

Required before release: native Win32 UI including all even-operation dialogs, WebView2 three-view host with shared environment, event-driven DOM coordination and safe idle resource reduction, persistent DPAPI account/session compatibility and private authorized HY1 contract transport, durable pending gather/print/correction guards and multi-process lock, atomic SKU write/cache invalidation, XLSX parity, printer selection/readback, browser profile reset and HKCU autostart, unified new icon/metadata/footer/shortcut, all runtime alerts, remove C# loose operation and recorder from new distribution and CI, Windows GUI/upgrade/security/benchmark tests, real WMS and printer verification. Do not merge or tag v2.0.0 until these gates pass.

No diagnostics recording, telemetry, screenshots, technical log collection/export or automatic updater. Preserve local print history, correction history, SKU watch, explicit account config and protected gathering session. No deletion of legacy local data without authorization. Existing v1.8.20 session rules remain authoritative: no automatic replay, logout only by operator, reject server-invalid session and require deliberate sign-in. Network only for authorized WMS/WebView2 and the existing HY1 gathering API; no cloud services added. The app is free and independent, not official WMS software.

Second checkpoint: added typed XLSX exports for print/correction history, atomic SKU file replacement, and a raw current-user DPAPI wrapper with synthetic roundtrip test. Full session schema binding/transport and C# cross-version fixture test still required. These modules are not yet integrated into a GUI or network client.

Third checkpoint: local HY1/CLIENT account and session models, DPAPI-protected storage, explicit paused state, active-session configuration lock, durable pending marker and exclusive operation file lock. Transport, activation password check, independent server status readback and full cross-version binding fixture remain unimplemented. Binding uses the exact persisted account JSON bytes; forward migration from canonical C# files is intended, rollback with newly saved non-ASCII credentials requires validation. No real credentials or service contract are included.
