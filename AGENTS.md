# Hỗ trợ nghiệp vụ hàng chẵn — current authority

Canonical repo: tamnv2/supra-auto-in-tem-pack-le. Independent of all other projects.

Current owner decision 2026-12-06: Rust 2.0.0, even-only, native Windows UI, no loose operation or recorder/logs/telemetry, no automatic update. Read docs/V2.0.0_RUST_EVEN_ONLY.md then README and rust-agent source. Older docs are historical only; old code is retained in tag v1.8.20, not the active build.

Branch -> PR -> Windows CI PASS -> review -> merge -> immutable versioned ZIP + SHA256. Field PASS requires real WMS and printer; never infer it from CI. Owner authorized publication of v2.0.0; describe field validation separately. Never write or upload credentials, WMS HTML, private contract or user records. Preserve local business records, DPAPI HY1 session, single-job guards, exact semantic target/readback and no replay of uncertain writes. No elevation/policy bypass. 
