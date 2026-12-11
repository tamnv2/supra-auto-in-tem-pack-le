# Hỗ trợ nghiệp vụ hàng chẵn — current authority

Canonical repo: tamnv2/supra-auto-in-tem-pack-le. Independent of all other projects.

Current owner decision 2026-12-08: Rust 2.0.11, even-only, native Windows UI, no loose operation or recorder/logs/telemetry, no automatic update. Read docs/V2.0.0_RUST_EVEN_ONLY.md then README and rust-agent source. Older docs are historical only; old code is retained in tag v1.8.20, not the active build.

Branch -> PR -> Windows CI PASS -> review -> merge -> immutable versioned single EXE + verified SHA256 in release notes. Field PASS requires real WMS and printer; never infer it from CI. Owner authorized publication of v2.0.11; describe field validation separately. Never commit credentials, WMS HTML, private contract or user records. Owner-approved HY1-only profile may be embedded in release binaries via repository secret; no HY2, no raw profile in git/artifacts/logs, no credentials in binaries. Release requires exact hash + embedded profile smoke. Preserve local business records, DPAPI HY1 session, single-job guards, exact semantic target/readback and no replay of uncertain writes. No elevation/policy bypass. 

Storage relocation: explicit owner action only; keep source backups, fixed per-user location pointer and lock, no overwrite/merge or fallback to empty data, close WebView2, verify copy before commit, preserve pending markers and DPAPI. No continuous size scans.

Current owner decision 2026-12-11: v2.0.12 scope is bounded sequential even-label print batches (max 100), durable local per-batch business history and resume/explicit reconciliation, and independent browser view/interaction lock. Preserve v2.0.11 gather fixes. Do not report WMS or physical printer field PASS from CI.
