@echo off
where cargo >nul 2>nul || (echo Install Rust first from https://rustup.rs and run this again. & pause & exit /b 1)
cargo build --release --bin rapid-restore
if errorlevel 1 (pause & exit /b 1)
copy /y target\release\rapid-restore.exe "Rapid Restore.exe"
echo Done: "Rapid Restore.exe" is in this folder.
pause
