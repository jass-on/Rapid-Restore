# Rapid Restore (Rust)

- `src/lib.rs` – all G-code logic (std only), checked identical to the web and Python versions.
- `src/bin/cli.rs` – command-line tool.
- `src/main.rs` – native egui window with a drag-and-drop field (needs eframe + rfd from crates.io).

Build on Windows: install Rust (rustup.rs), then double-click `build-windows.bat` -> `Rapid Restore.exe`.

What this does is automatically detect the most frequent Z value that is larger than 0, this is pretty much always going to be your retract height. There are other apps out there, but none of them do it automatically. There is a setting for custom feedrates, so you can make the rapids any speed you want.

I also added the functionality of automatic tool changes. I prefix all my files OP1, OP2. OP3 etc for each tool. What this app does is look for that and it will paste them into 1 file, sequentially based on that number. This is all automatic based on file naming. There is a setting to change the prefix, tho you will need to press the clear button and drag and drop the files in again for it to take effect. It inserts M5 commands between tools, and there is a setting for spindle ramp up/down times to pause the program.


I have not had a chance to fully test the ATC functionality since I havent finished my ATC tool rack.
