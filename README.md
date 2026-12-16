# Rapid Restore (Rust) Restore rapid movements to Fusion hobbyist version.

<img width="1332" height="1016" alt="Screenshot 2026-12-06 123511" src="https://github.com/user-attachments/assets/460b579a-728b-4700-95c8-11415fbd0049" />

What this does is automatically detect your retract height: the Z the tool most often stops at after a straight-up feed move (if a file has none, the most frequent Z value larger than 0 is used). There are other apps out there, but none of them do it automatically. There is a setting for custom feedrates, so you can make the rapids any speed you want.

I also added the functionality of automatic tool changes. I prefix all my files OP1, OP2. OP3 etc for each tool. What this app does is look for that and it will paste them into 1 file, sequentially based on that number. This is all automatic based on file naming. There is a setting to change the prefix, tho you will need to press the clear button and drag and drop the files in again for it to take effect. It inserts M5 commands between tools, and there is a setting for spindle ramp up/down times to pause the program.


The ATC functions are still in testing.


- `src/lib.rs` – all G-code logic (std only), checked identical to the web and Python versions.
- `src/bin/cli.rs` – command-line tool.
- `src/main.rs` – native egui window with a drag-and-drop field (needs eframe + rfd from crates.io).

## License

Rapid Restore is free software, licensed under the [GNU General Public License v3.0](LICENSE).

## Web version

A browser version lives in `docs/index.html`. With GitHub Pages enabled (Settings > Pages > Deploy from branch `main`, folder `/docs`) it opens at https://jass-on.github.io/Rapid-Restore/
