//! Command-line front end, mainly for checking results:
//!   rr-cli [--safe N] [--rapid-f N] [--auto-z] [--ramp-up N] [--ramp-down N] file1.nc file2.nc ...
//! Prints the combined ATC text when two or more files are ATC-checked, else the first file.
use rapid_restore::*;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut s = Settings::default();
    let mut paths = vec![];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--safe" => { i += 1; s.default_safe = args[i].parse().unwrap(); }
            "--rapid-f" => { i += 1; s.rapid_f = args[i].clone(); }
            "--auto-z" => s.auto_z = true,
            "--detect-atc" => s.detect_atc = true,
            "--manual-tc" => s.manual_tc = true,
            "--pickup" => { i += 1; s.pickup_loc = args[i].clone(); }
            "--ramp-up" => { i += 1; s.ramp_up = args[i].parse().unwrap(); }
            "--ramp-down" => { i += 1; s.ramp_down = args[i].parse().unwrap(); }
            "--sample" => paths.push("--sample".to_string()),
            p => paths.push(p.to_string()),
        }
        i += 1;
    }
    let mut e = Engine::new(s);
    for p in &paths {
        if p == "--sample" { e.add_file("example.nc", SAMPLE, false); continue; }
        let path = std::path::Path::new(p);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        e.add_file(&name, &read_text(path).unwrap(), false);
    }
    e.recompute();
    for f in &e.files { eprintln!("{} -> {:?}", f.name, f.desc); }
    e.cur = 0;
    let (f, a, t, l) = e.stats();
    eprintln!("found={} applied={} saved={} lines={}", f, a, t, l);
    print!("{}", e.display_text());
}
