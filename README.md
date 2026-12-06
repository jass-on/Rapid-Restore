# Rapid Restore (Rust)

- `src/lib.rs` – all G-code logic (std only), checked identical to the web and Python versions.
- `src/bin/cli.rs` – command-line tool.
- `src/main.rs` – native egui window with a drag-and-drop field (needs eframe + rfd from crates.io).

Build on Windows: install Rust (rustup.rs), then double-click `build-windows.bat` -> `Rapid Restore.exe`.
