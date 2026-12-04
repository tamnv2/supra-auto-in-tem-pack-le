# Alpha.4 — development only
- Alpha.2 core and existing Windows regression passed.
- Alpha.3 failed Rust compile E0597/E0502 in SKU preference name learning because unrelated borrowed iterators shared a lifetime. Alpha.4 splits lifetimes; pending CI.
- Added pure ordered loose packing protocol with checkpoints, wait gates, one-shot commands and recovery tests. Browser adapter still missing; must validate SO/DO and quantity readback, cancellation, generation, exact stable polling and final history on all exits in integration.
- Still missing native UI, WebView2 bridge, complete even/loose orchestration, diagnostics/recorder, column settings, autostart, executable packaging and field parity. No release.
