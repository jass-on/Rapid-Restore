//! Rapid Restore core: restores G0 rapids in Fusion 360 hobbyist G-code and
//! joins programs into one -ATC file. Standard library only.

use std::collections::{BTreeSet, HashMap};

pub const SAMPLE: &str = "(Example program, Fusion 360 hobbyist style: every move is G1)\nN10 G90 G94 G17 G21\nN15 G53 G0 Z0.\nN20 T1 M6\nN25 S12000 M3\nN30 G1 X0 Y0 Z15. F3000\nN35 G1 Z5. F1920\nN40 G1 X30 Y10\nN45 G1 Z2.9 F1350.3\nN50 G1 Z-1. F600\nN55 G1 X60 F1200\nN60 G1 Y40\nN65 G1 X30\nN70 G1 Y10\nN75 G1 Z5. F1920\nN80 G1 X80 Y10\nN85 G1 Z2.9 F1350.3\nN90 G1 Z-1. F600\nN95 G1 X110 F1200\nN100 G1 Y40\nN105 G1 Z5. F1920\nN110 G1 X0 Y0\nN115 G1 Z15.\nN120 M5\nN125 G53 G0 Z0.\nN130 M30";

const NOTICE: [&str; 4] = [
    "(WHEN USING FUSION FOR PERSONAL USE, THE FEEDRATE OF RAPID)",
    "(MOVES IS REDUCED TO MATCH THE FEEDRATE OF CUTTING MOVES,)",
    "(WHICH CAN INCREASE MACHINING TIME. UNRESTRICTED RAPID MOVES)",
    "(ARE AVAILABLE WITH A FUSION SUBSCRIPTION.)",
];

// ---------------------------------------------------------------------------
// Small text helpers (the original used regular expressions)
// ---------------------------------------------------------------------------

/// Format like G-code / JavaScript: 8000, 1350.3
pub fn num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{}", v) }
}
pub fn fmt_z(v: f64) -> String {
    if v == v.trunc() { format!("{:.1}", v) } else { format!("{}", v) }
}
pub fn fmt_time(s: f64) -> String {
    let s = s.round() as i64;
    if s < 60 { return format!("{}s", s); }
    let (m, r) = (s / 60, s % 60);
    format!("{}m {}{}s", m, if r < 10 { "0" } else { "" }, r)
}

/// Split at the first ';' or '(' into (code, comment tail).
pub fn split_line(line: &str) -> (&str, &str) {
    match line.find(|c| c == ';' || c == '(') {
        Some(p) => (&line[..p], &line[p..]),
        None => (line, ""),
    }
}

/// Matches [-+]? (\d+ \.? \d* | \. \d+) starting at i; returns the end index.
fn parse_number(c: &[char], mut i: usize) -> Option<usize> {
    if i < c.len() && (c[i] == '+' || c[i] == '-') { i += 1; }
    if i < c.len() && c[i].is_ascii_digit() {
        while i < c.len() && c[i].is_ascii_digit() { i += 1; }
        if i < c.len() && c[i] == '.' { i += 1; }
        while i < c.len() && c[i].is_ascii_digit() { i += 1; }
        Some(i)
    } else if i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit() {
        i += 1;
        while i < c.len() && c[i].is_ascii_digit() { i += 1; }
        Some(i)
    } else { None }
}

fn skip_ws(c: &[char], mut i: usize) -> usize {
    while i < c.len() && c[i].is_whitespace() { i += 1; }
    i
}

/// Letter, optional spaces, number. Returns (letter, value, end).
fn try_word(c: &[char], i: usize) -> Option<(char, f64, usize)> {
    if !c[i].is_ascii_alphabetic() { return None; }
    let j = skip_ws(c, i + 1);
    let end = parse_number(c, j)?;
    let s: String = c[j..end].iter().collect();
    let v: f64 = s.trim_start_matches('+').parse().ok()?;
    Some((c[i].to_ascii_uppercase(), v, end))
}

pub fn words(code: &str) -> Vec<(char, f64)> {
    let c: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if let Some((l, v, end)) = try_word(&c, i) { out.push((l, v)); i = end; } else { i += 1; }
    }
    out
}

/// Find `letter` followed by digits whose text satisfies `pred`, not preceded by a
/// letter and not followed by '.', like (?<![A-Za-z])L...(?![\d.]).
fn find_codes(code: &str, letter: char, pred: &dyn Fn(&str) -> bool) -> Vec<(usize, usize)> {
    let c: Vec<char> = code.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if c[i].to_ascii_uppercase() == letter && (i == 0 || !c[i - 1].is_ascii_alphabetic()) {
            let mut j = i + 1;
            while j < c.len() && c[j].is_ascii_digit() { j += 1; }
            if j > i + 1 && !(j < c.len() && c[j] == '.') {
                let d: String = c[i + 1..j].iter().collect();
                if pred(&d) { out.push((i, j)); i = j; continue; }
            }
        }
        i += 1;
    }
    out
}

fn chars_slice(code: &str, a: usize, b: usize) -> String { code.chars().skip(a).take(b - a).collect() }

fn is_g_motion(d: &str) -> bool { let t = d.trim_start_matches('0'); t.is_empty() || t == "1" || t == "2" || t == "3" }
/// True when the line has an M6 / M06 tool change in its code (comments ignored).
pub fn has_m6(line: &str) -> bool {
    !find_codes(split_line(line).0, 'M', &|d| is_zeros_then(d, "6")).is_empty()
}
fn is_zeros_then(d: &str, suffix: &str) -> bool { d.trim_start_matches('0') == suffix }

fn find_f(code: &str) -> Option<(usize, usize)> {
    let c: Vec<char> = code.chars().collect();
    for i in 0..c.len() {
        if c[i].to_ascii_uppercase() == 'F' && (i == 0 || !c[i - 1].is_ascii_alphabetic()) {
            let j = skip_ws(&c, i + 1);
            if let Some(end) = parse_number(&c, j) { return Some((i, end)); }
        }
    }
    None
}

fn has_s_word(code: &str) -> bool {
    let c: Vec<char> = code.chars().collect();
    for i in 0..c.len() {
        if c[i].to_ascii_uppercase() == 'S' && (i == 0 || !c[i - 1].is_ascii_alphabetic()) {
            let mut j = skip_ws(&c, i + 1);
            if j < c.len() && (c[j] == '+' || c[j] == '-') { j += 1; }
            if j < c.len() && c[j].is_ascii_digit() { return true; }
            if j + 1 < c.len() && c[j] == '.' && c[j + 1].is_ascii_digit() { return true; }
        }
    }
    false
}

/// Replace the first G0-G3 word with G<g>, or add one at the start of the line.
pub fn set_g(raw: &str, g: i32) -> String {
    let (code, tail) = split_line(raw);
    if let Some(&(a, b)) = find_codes(code, 'G', &is_g_motion).first() {
        return format!("{}G{}{}{}", chars_slice(code, 0, a), g, chars_slice(code, b, code.chars().count()), tail);
    }
    // prefix = ^\s*(N\d+\s*)?
    let c: Vec<char> = code.chars().collect();
    let mut i = skip_ws(&c, 0);
    if i < c.len() && (c[i] == 'N' || c[i] == 'n') {
        let mut j = i + 1;
        while j < c.len() && c[j].is_ascii_digit() { j += 1; }
        if j > i + 1 { i = skip_ws(&c, j); }
    }
    format!("{}G{} {}{}", chars_slice(code, 0, i), g, chars_slice(code, i, c.len()), tail)
}

pub fn with_f(line: &str, f: f64) -> String {
    let (code, tail) = split_line(line);
    if let Some((a, b)) = find_f(code) {
        return format!("{}F{}{}{}", chars_slice(code, 0, a), num(f), chars_slice(code, b, code.chars().count()), tail);
    }
    let base = code.trim_end();
    if tail.is_empty() { format!("{} F{}", base, num(f)) } else { format!("{} F{} {}", base, num(f), tail) }
}

fn strip_paren_comments(raw: &str) -> String {
    let c: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '(' {
            if let Some(off) = c[i + 1..].iter().position(|&x| x == ')') {
                out.push(' ');
                i += off + 2;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn is_int_in(v: f64, set: &[i64]) -> bool { v == v.trunc() && set.contains(&(v as i64)) }
const CYC: [i64; 12] = [73, 74, 76, 81, 82, 83, 84, 85, 86, 87, 88, 89];
const SKIP_SAFE: [i64; 6] = [53, 28, 30, 10, 92, 4];

// ---------------------------------------------------------------------------
// Analysis and rebuild
// ---------------------------------------------------------------------------

/// Private-use character put in front of changed lines while building the Text view.
#[derive(Clone, Debug)]
pub struct AtcRow { pub pos: usize, pub tool: u32, pub name: String, pub lines: usize, pub m6: String, pub prev: String, pub ramps: usize, pub last: bool }

pub const MARK: char = '\u{E000}';

#[derive(Clone)]
pub struct ChangeRow { pub i: usize, pub cand: bool, pub kind: String, pub before: String, pub after: String }

#[derive(Clone, Debug)]
pub struct Cand { pub i: usize, pub kind: &'static str, pub before: String, pub after: String, pub saved: f64 }

fn last(ws: &[(char, f64)], l: char) -> Option<f64> {
    let mut r = None;
    for &(a, v) in ws { if a == l { r = Some(v); } }
    r
}

/// Largest Z above 0 in the file, ignoring lines that hold G28, G30, G53, G10, G92 or G4.
pub fn max_pos_z(lines: &[String]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for line in lines {
        let ws = words(split_line(line).0);
        if ws.iter().any(|&(l, v)| l == 'G' && is_int_in(v, &SKIP_SAFE)) { continue; }
        for &(l, v) in &ws {
            if l == 'Z' && v > 0.0 && best.map_or(true, |b| v > b) { best = Some(v); }
        }
    }
    best
}

pub fn analyze(lines: &[String], safe: f64, custom_f: f64) -> (Vec<Cand>, Vec<String>) {
    let tol = 0.0005;
    let mut cands = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let (mut abs_mode, mut mode): (bool, Option<i32>) = (true, None);
    let (mut x, mut y, mut z, mut f): (Option<f64>, Option<f64>, Option<f64>, Option<f64>) = (None, None, None, None);
    let mut at_safe = false;
    let at_s = |v: f64| (v - safe).abs() <= tol;
    for (i, raw) in lines.iter().enumerate() {
        let stripped = strip_paren_comments(raw);
        let code = stripped.split(';').next().unwrap_or("");
        let ws = words(code);
        if ws.is_empty() { continue; }
        let (mut explicit, mut mach, mut skip, mut cyc) = (None::<i32>, false, false, false);
        for &(l, v) in &ws {
            if l == 'G' {
                if v == 90.0 { abs_mode = true; }
                else if v == 91.0 {
                    abs_mode = false;
                    let m = "This program switches to incremental mode (G91). Moves in that mode are left alone.".to_string();
                    if !notes.contains(&m) { notes.push(m); }
                } else if (0.0..=3.0).contains(&v) && v == v.trunc() { explicit = Some(v as i32); }
                else if v == 80.0 { mode = None; }
                else if is_int_in(v, &CYC) { cyc = true; }
                else if is_int_in(v, &[53, 28, 30]) { mach = true; }
                else if is_int_in(v, &[10, 92, 4]) { skip = true; }
            } else if l == 'M' && v == 6.0 { at_safe = false; }
            else if l == 'F' && v > 0.0 { f = Some(v); }
        }
        if explicit.is_some() { mode = explicit; }
        if cyc { mode = None; at_safe = false; continue; }
        if mach { z = None; at_safe = false; continue; }
        if skip { continue; }
        let (nx, ny, nz) = (last(&ws, 'X'), last(&ws, 'Y'), last(&ws, 'Z'));
        let other = ['A', 'B', 'C'].iter().any(|&l| last(&ws, l).is_some());
        let has_xy = nx.is_some() || ny.is_some();
        let has_z = nz.is_some();
        let motion = (has_xy || has_z || other || explicit.is_some()) && matches!(mode, Some(0) | Some(1) | Some(2) | Some(3));
        if !motion { continue; }
        if !abs_mode { x = None; y = None; z = None; at_safe = false; continue; }
        let mut kind: Option<&'static str> = None;
        match mode {
            Some(1) => {
                if other { at_safe = false; }
                else if let Some(nzv) = nz {
                    if !has_xy && z.map_or(false, |zv| at_s(zv)) && nzv > safe + tol {
                        kind = Some("Clearance Height"); at_safe = false;
                    } else if at_s(nzv) {
                        if let Some(zv) = z {
                            if zv < safe - tol { kind = Some(if has_xy { "Retract" } else { "Lift" }); }
                            else if !has_xy && zv >= safe - tol { kind = Some("Approach"); }
                            else if at_s(zv) && has_xy && at_safe { kind = Some("Traverse"); }
                        }
                        at_safe = true;
                    } else { at_safe = false; }
                } else if at_safe && has_xy { kind = Some("Traverse"); }
            }
            Some(0) => { if let Some(nzv) = nz { at_safe = at_s(nzv); } }
            _ => { if has_z { at_safe = false; } }
        }
        if let Some(k) = kind {
            let dx = match (nx, x) { (Some(a), Some(b)) => a - b, _ => 0.0 };
            let dy = match (ny, y) { (Some(a), Some(b)) => a - b, _ => 0.0 };
            let dz = match (nz, z) { (Some(a), Some(b)) => a - b, _ => 0.0 };
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let eff = if custom_f > 0.0 { custom_f } else { 0.0 };
            let saved = match f { Some(fv) if fv != 0.0 && eff > fv => (dist / fv - dist / eff) * 60.0, _ => 0.0 };
            if k == "Retract" {
                let after = set_g(raw, 1);
                if after != *raw { cands.push(Cand { i, kind: k, before: raw.clone(), after, saved: 0.0 }); }
            } else {
                let mut after = set_g(raw, 0);
                if custom_f > 0.0 { after = with_f(&after, custom_f); }
                cands.push(Cand { i, kind: k, before: raw.clone(), after, saved });
            }
        }
        if nx.is_some() { x = nx; }
        if ny.is_some() { y = ny; }
        if nz.is_some() { z = nz; }
    }
    (cands, notes)
}

pub fn build(lines: &[String], cands: &[Cand], rejected: &BTreeSet<usize>, custom_f: f64) -> Vec<String> {
    let acc: BTreeSet<usize> = cands.iter().filter(|c| !rejected.contains(&c.i)).map(|c| c.i).collect();
    let ret: BTreeSet<usize> = cands.iter().filter(|c| !rejected.contains(&c.i) && c.kind == "Retract").map(|c| c.i).collect();
    let mut res: Vec<String> = lines.to_vec();
    let (mut om, mut out): (Option<i32>, Option<i32>) = (None, None);
    let (mut f_orig, mut f_out): (Option<f64>, Option<f64>) = (None, None);
    for (i, raw) in lines.iter().enumerate() {
        let ws = words(split_line(raw).0);
        if ws.is_empty() { continue; }
        let (mut e, mut cyc, mut skip) = (None::<i32>, false, false);
        let mut fw = None;
        for &(l, v) in &ws { if l == 'F' && v > 0.0 { fw = Some(v); } }
        if let Some(v) = fw { f_orig = Some(v); f_out = Some(v); }
        for &(l, v) in &ws {
            if l != 'G' { continue; }
            if (0.0..=3.0).contains(&v) && v == v.trunc() { e = Some(v as i32); }
            else if v == 80.0 { om = None; out = None; }
            else if is_int_in(v, &CYC) { cyc = true; }
            else if is_int_in(v, &SKIP_SAFE) { skip = true; }
        }
        if e.is_some() { om = e; }
        if cyc { om = None; out = None; continue; }
        if skip { if e.is_some() { out = e; } continue; }
        let axis = ws.iter().any(|&(l, _)| "XYZABC".contains(l));
        let motion = e.is_some() || (axis && om.is_some());
        if !motion { continue; }
        let is_ret = ret.contains(&i);
        let want = if is_ret { Some(1) } else if acc.contains(&i) { Some(0) } else { om };
        let w = want.unwrap_or(0);
        if e.is_some() { if want != e { res[i] = set_g(raw, w); } out = want; }
        else { if want != out { res[i] = set_g(raw, w); } out = want; }
        if is_ret && e.is_none() { res[i] = set_g(raw, 1); }
        if acc.contains(&i) && !is_ret && custom_f > 0.0 { res[i] = with_f(&res[i], custom_f); f_out = Some(custom_f); }
        else if want != Some(0) && fw.is_none() && f_orig.is_some() && f_out != f_orig {
            res[i] = with_f(&res[i], f_orig.unwrap());
            f_out = f_orig;
        }
    }
    res
}

fn norm_comment(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.replace("( ", "(").replace(" )", ")").trim().to_uppercase()
}

pub fn drop_notice(lines: Vec<String>) -> Vec<String> {
    let set: Vec<String> = NOTICE.iter().map(|t| norm_comment(t)).collect();
    lines.into_iter().filter(|l| !set.contains(&norm_comment(l))).collect()
}

fn all_z(lines: &[String], f: &dyn Fn(&str) -> bool) -> Vec<f64> { let _ = (lines, f); vec![] }

/// Most common positive Z on G0/G1 moves, ignoring Z15. None for G91 files.
pub fn detect_safe(lines: &[String]) -> Option<f64> {
    let _ = all_z;
    let mut mode: Option<f64> = None;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let ws = words(split_line(line).0);
        let gs: Vec<f64> = ws.iter().filter(|w| w.0 == 'G').map(|w| w.1).collect();
        if gs.iter().any(|&g| g == 91.0) { return None; }
        if gs.iter().any(|&g| is_int_in(g, &SKIP_SAFE) || (g == g.trunc() && (73.0..=89.0).contains(&g) && g != 80.0)) { continue; }
        for &g in &gs { if (0.0..=3.0).contains(&g) { mode = Some(g); } }
        if !(mode == Some(0.0) || mode == Some(1.0)) { continue; }
        for &(l, v) in &ws {
            if l == 'Z' && v > 0.0 && (v - 15.0).abs() >= 1e-9 { *counts.entry(format!("{:.4}", v)).or_insert(0) += 1; }
        }
    }
    best_key(&counts)
}

fn best_key(counts: &HashMap<String, usize>) -> Option<f64> {
    let mut best: Option<(&String, usize, f64)> = None;
    for (k, &n) in counts {
        let v: f64 = k.parse().unwrap();
        let better = match best { None => true, Some((_, bn, bv)) => n > bn || (n == bn && v < bv) };
        if better { best = Some((k, n, v)); }
    }
    best.map(|b| b.2)
}

/// Auto Z: the most common Z the tool stops at after a straight-up feed move (a retract), ties go to the lower Z.
/// Falls back to the most common positive Z on any line when the program has no straight-up feed moves.
pub fn top_z(lines: &[String]) -> Option<f64> {
    let (mut mode, mut z, mut abs_mode): (Option<f64>, Option<f64>, bool) = (None, None, true);
    let mut rc: HashMap<String, usize> = HashMap::new();
    for line in lines {
        let ws = words(split_line(line).0);
        let gs: Vec<f64> = ws.iter().filter(|w| w.0 == 'G').map(|w| w.1).collect();
        if gs.iter().any(|&g| g == 90.0) { abs_mode = true; }
        if gs.iter().any(|&g| g == 91.0) { abs_mode = false; }
        if gs.iter().any(|&g| is_int_in(g, &SKIP_SAFE) || (g == g.trunc() && (73.0..=89.0).contains(&g) && g != 80.0)) { z = None; continue; }
        for &g in &gs { if (0.0..=3.0).contains(&g) && g == g.trunc() { mode = Some(g); } }
        let has_xy = ws.iter().any(|w| w.0 == 'X' || w.0 == 'Y');
        let nz = last(&ws, 'Z');
        let nzv = match nz { Some(v) => v, None => continue };
        if !abs_mode { z = None; continue; }
        if mode == Some(1.0) && !has_xy && z.map_or(false, |zv| nzv > zv + 0.0005) && nzv > 0.0 {
            *rc.entry(format!("{:.4}", nzv)).or_insert(0) += 1;
        }
        z = Some(nzv);
    }
    if let Some(v) = best_key(&rc) { return Some(v); }
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines {
        for (l, v) in words(split_line(line).0) {
            if l == 'Z' && v > 0.0 { *counts.entry(format!("{:.4}", v)).or_insert(0) += 1; }
        }
    }
    best_key(&counts)
}

/// Every different Z above 0 in the file, largest first.
pub fn all_positive_z(lines: &[String]) -> Vec<f64> {
    let mut v: Vec<f64> = Vec::new();
    for line in lines {
        for (l, z) in words(split_line(line).0) {
            if l == 'Z' && z > 0.0 {
                let r: f64 = format!("{:.4}", z).parse().unwrap();
                if !v.contains(&r) { v.push(r); }
            }
        }
    }
    v.sort_by(|a, b| b.partial_cmp(a).unwrap());
    v
}

// ---------------------------------------------------------------------------
// Settings, files, engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Settings {
    pub default_safe: f64,
    pub auto_z: bool,
    pub detect_atc: bool,
    pub atc_prefix: String,
    pub rapid_f: String,
    pub ramp_up: i64,
    pub ramp_down: i64,
    pub save_dir: String,
    pub manual_tc: bool,
    pub pickup_loc: String,
    pub signal_gcode: String,
    pub presets: Vec<f64>,
    pub fpresets: Vec<f64>,
    pub dark: bool,
    pub accent: String,
    pub bg: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { default_safe: 5.0, auto_z: false, detect_atc: false, atc_prefix: "OP".into(), rapid_f: String::new(),
                   ramp_up: 800, ramp_down: 800, save_dir: String::new(), manual_tc: false, pickup_loc: String::new(), signal_gcode: String::new(), presets: vec![5.0], fpresets: vec![], dark: true, accent: "orange".into(), bg: "default".into() }
    }
}

impl Settings {
    pub fn to_text(&self) -> String {
        let list = |v: &Vec<f64>| v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(",");
        format!("default_safe={}\nauto_z={}\ndetect_atc={}\natc_prefix={}\nrapid_f={}\nramp_up={}\nramp_down={}\nsave_dir={}\nmanual_tc={}\npickup_loc={}\nsignal_gcode={}\npresets={}\nfpresets={}\ndark={}\naccent={}\nbg={}\n",
            num(self.default_safe), self.auto_z, self.detect_atc, self.atc_prefix, self.rapid_f, self.ramp_up,
            self.ramp_down, self.save_dir, self.manual_tc, self.pickup_loc, self.signal_gcode, list(&self.presets), list(&self.fpresets), self.dark, self.accent, self.bg)
    }
    pub fn from_text(t: &str) -> Settings {
        let mut s = Settings::default();
        let list = |v: &str| v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect::<Vec<f64>>();
        for line in t.lines() {
            if let Some((k, v)) = line.split_once('=') {
                match k {
                    "default_safe" => if let Ok(x) = v.parse() { s.default_safe = x },
                    "auto_z" => s.auto_z = v == "true",
                    "detect_atc" => s.detect_atc = v == "true",
                    "atc_prefix" => s.atc_prefix = v.to_string(),
                    "rapid_f" => s.rapid_f = v.to_string(),
                    "ramp_up" => if let Ok(x) = v.parse() { s.ramp_up = x },
                    "ramp_down" => if let Ok(x) = v.parse() { s.ramp_down = x },
                    "save_dir" => s.save_dir = v.to_string(),
                    "manual_tc" => s.manual_tc = v == "true",
                    "pickup_loc" => s.pickup_loc = v.to_string(),
                    "signal_gcode" => s.signal_gcode = v.to_string(),
                    "presets" => s.presets = list(v),
                    "fpresets" => s.fpresets = list(v),
                    "dark" => s.dark = v == "true",
                    "accent" => s.accent = v.to_string(),
                    "bg" => s.bg = v.to_string(),
                    _ => {}
                }
            }
        }
        s
    }
}

/// Tool line near the top of a Fusion file, e.g. `(T36 D=10. CR=0. - ZMIN=-32. - FLAT END MILL)`.
/// Returns it without the brackets, CR and ZMIN: `T36 D=10. - FLAT END MILL`.
pub fn tool_desc(lines: &[String]) -> Option<String> {
    for l in lines.iter().take(40) {
        let t = l.trim();
        let b = t.as_bytes();
        if t.len() > 3 && b[0] == b'(' && b[1].to_ascii_uppercase() == b'T' && b[2].is_ascii_digit() && t.ends_with(')') {
            let inner = &t[1..t.len() - 1];
            let parts: Vec<String> = inner.split(" - ")
                .map(|p| p.trim())
                .filter(|p| !p.to_uppercase().starts_with("ZMIN"))
                .map(|p| p.split_whitespace().filter(|w| !w.to_uppercase().starts_with("CR=")).collect::<Vec<_>>().join(" "))
                .filter(|p| !p.is_empty())
                .collect();
            if !parts.is_empty() { return Some(parts.join(" - ")); }
        }
    }
    None
}

#[derive(Clone)]
pub struct FileItem {
    pub name: String,
    pub lines: Vec<String>,
    pub sample: bool,
    pub rejected: BTreeSet<usize>,
    pub cands: Vec<Cand>,
    pub notes: Vec<String>,
    pub custom: bool,
    pub manual: Option<f64>,
    pub safe: Option<f64>,
    pub tc: bool,
    pub tool: u32,
    pub auto: Option<f64>,
    pub desc: Option<String>,
}

impl FileItem {
    pub fn new(name: &str, text: &str, sample: bool) -> FileItem {
        let t = text.replace("\r\n", "\n").replace('\r', "\n");
        let t = t.trim_end_matches('\n');
        let lines: Vec<String> = t.split('\n').map(|s| s.to_string()).collect();
        let auto = top_z(&lines);
        let desc = tool_desc(&lines);
        FileItem { name: name.to_string(), lines, sample, rejected: BTreeSet::new(), cands: vec![], notes: vec![],
                   custom: false, manual: None, safe: None, tc: false, tool: 1, auto, desc }
    }
    pub fn applied(&self) -> usize { self.cands.iter().filter(|c| !self.rejected.contains(&c.i)).count() }
}

pub struct Engine { pub s: Settings, pub files: Vec<FileItem>, pub cur: usize }

fn name_stem(name: &str) -> String {
    let stem = match name.rfind('.') { Some(p) if p > 0 => &name[..p], _ => name };
    let stem = if stem.is_empty() { "program" } else { stem };
    stem.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

impl Engine {
    pub fn new(s: Settings) -> Engine { Engine { s, files: vec![], cur: 0 } }

    pub fn custom_f(&self) -> f64 {
        match self.s.rapid_f.trim().parse::<f64>() { Ok(v) if v > 0.0 => v, _ => 0.0 }
    }
    pub fn base_safe(&self, f: &FileItem) -> Option<f64> {
        if self.s.auto_z { return f.auto; }
        if f.custom { if let Some(m) = f.manual { return Some(m); } }
        Some(self.s.default_safe)
    }
    pub fn refresh_safes(&mut self) {
        let safes: Vec<Option<f64>> = self.files.iter().map(|f| self.base_safe(f)).collect();
        for (f, s) in self.files.iter_mut().zip(safes) { f.safe = s; }
    }

    /// Does the name start with the ATC prefix? Returns the number after it (0 if none).
    pub fn prefix_match(&self, name: &str) -> Option<u32> {
        let p = self.s.atc_prefix.to_lowercase();
        if p.is_empty() { return None; }
        let n = name.to_lowercase();
        if !n.starts_with(&p) { return None; }
        let rest: Vec<char> = n[p.len()..].chars().collect();
        let mut i = 0;
        while i < rest.len() && (rest[i].is_whitespace() || rest[i] == '_' || rest[i] == '-') { i += 1; }
        let mut j = i;
        while j < rest.len() && rest[j].is_ascii_digit() { j += 1; }
        if j > i { Some(rest[i..j].iter().collect::<String>().parse().unwrap_or(0)) } else { Some(0) }
    }
    pub fn auto_atc_idx(&mut self, idx: usize) {
        if !self.s.detect_atc || self.files[idx].sample { return; }
        if let Some(n) = self.prefix_match(&self.files[idx].name) {
            let f = &mut self.files[idx];
            f.tc = true;
            if (1..=30).contains(&n) { f.tool = n; }
        }
    }
    pub fn auto_atc_all(&mut self) { for i in 0..self.files.len() { self.auto_atc_idx(i); } }
    pub fn atc_files(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.files.len()).filter(|&i| self.files[i].tc).collect();
        v.sort_by_key(|&i| (self.files[i].tool, i));
        v
    }

    pub fn add_file(&mut self, name: &str, text: &str, sample: bool) {
        if self.files.len() == 1 && self.files[0].sample { self.files.clear(); }
        let mut f = FileItem::new(name, text, sample);
        f.safe = self.base_safe(&f);
        self.files.push(f);
        let idx = self.files.len() - 1;
        self.auto_atc_idx(idx);
        self.cur = idx;
    }

    pub fn analyze_all(&mut self) {
        let cf = self.custom_f();
        for f in self.files.iter_mut() {
            match f.safe {
                None => { f.cands = vec![]; f.notes = vec!["Enter a safe retract height to scan the program.".into()]; }
                Some(s) => {
                    let (c, n) = analyze(&f.lines, s, cf);
                    f.cands = c; f.notes = n;
                    let keep: BTreeSet<usize> = f.cands.iter().map(|c| c.i).collect();
                    f.rejected = f.rejected.intersection(&keep).cloned().collect();
                    if f.cands.is_empty() && !f.lines.is_empty() {
                        f.notes.push(format!("No moves reached Z {}. Check that the safe retract height matches the retract Z in your program.", num(s)));
                    }
                }
            }
        }
    }
    pub fn recompute(&mut self) { self.refresh_safes(); self.analyze_all(); }

    /// Every line that changes, in order: the rapids and retracts you can accept or reject, plus the
    /// follow-up lines that only get a G word put back. Lines with consecutive numbers form a group.
    pub fn change_rows(&self, idx: usize) -> Vec<ChangeRow> {
        let f = &self.files[idx];
        let res = build(&f.lines, &f.cands, &f.rejected, self.custom_f());
        let by_i: HashMap<usize, &Cand> = f.cands.iter().map(|c| (c.i, c)).collect();
        let mut rows = Vec::new();
        for (i, line) in f.lines.iter().enumerate() {
            if let Some(c) = by_i.get(&i) {
                rows.push(ChangeRow { i, cand: true, kind: c.kind.to_string(), before: c.before.clone(), after: c.after.clone() });
            } else if res.get(i).map_or(false, |r| r != line) {
                rows.push(ChangeRow { i, cand: false, kind: "Follow-up".to_string(), before: line.clone(), after: res[i].clone() });
            }
        }
        rows
    }

    pub fn out_for(&self, idx: usize) -> String { self.out_for_mark(idx, false) }

    /// Like `out_for`; with `mark` every line that differs from the original starts with MARK.
    pub fn out_for_mark(&self, idx: usize, mark: bool) -> String {
        let f = &self.files[idx];
        let mut res = build(&f.lines, &f.cands, &f.rejected, self.custom_f());
        if mark {
            for (i, l) in res.iter_mut().enumerate() {
                if *l != f.lines[i] { l.insert(0, MARK); }
            }
        }
        drop_notice(res).join("\n")
    }

    /// The Tool Pickup Location line, or empty when Manual Tool Change is off.
    pub fn pickup_line(&self) -> String {
        if self.s.manual_tc { self.s.pickup_loc.trim().to_string() } else { String::new() }
    }

    pub fn atc_text(&self) -> String { self.atc_text_mark(false) }

    pub fn atc_text_mark(&self, mark: bool) -> String {
        let order = self.atc_files();
        let mut parts: Vec<String> = Vec::new();
        let pick = self.pickup_line();
        for (n, &idx) in order.iter().enumerate() {
            let mut t = self.out_for_mark(idx, mark);
            // Manual Tool Change: the pickup line goes 2 lines before the M6 line of every program after the first
            if n > 0 && !pick.is_empty() {
                let tl: Vec<&str> = t.split('\n').collect();
                let at: std::collections::BTreeSet<usize> = tl.iter().enumerate()
                    .filter(|(_, ln)| has_m6(ln)).map(|(i, _)| i.saturating_sub(1)).collect();
                t = tl.iter().enumerate().map(|(i, ln)| {
                    if at.contains(&i) { format!("{}{}\n{}", if mark { MARK.to_string() } else { String::new() }, pick, ln) } else { ln.to_string() }
                }).collect::<Vec<_>>().join("\n");
            }
            if n + 1 < order.len() {
                t = t.split('\n').map(|ln| {
                    let (code, tail) = split_line(ln);
                    let spans = find_codes(code, 'M', &|d| is_zeros_then(d, "30"));
                    let mut out = String::new();
                    let mut pos = 0;
                    let cc = code.chars().count();
                    for (a, b) in spans { out += &chars_slice(code, pos, a); out += "M05"; pos = b; }
                    out += &chars_slice(code, pos, cc);
                    out + tail
                }).collect::<Vec<_>>().join("\n");
            }
            parts.push(t.trim_end().to_string());
        }
        let joined = parts.join("\n");
        let mut res: Vec<String> = Vec::new();
        for ln in joined.split('\n') {
            let code = split_line(ln).0;
            if !find_codes(code, 'M', &|d| is_zeros_then(d, "5")).is_empty() {
                res.push(format!("{}\nG04 P{}\n\n\n", ln, self.s.ramp_down));
            } else if has_s_word(code) {
                res.push(format!("{}\nG04 P{}", ln, self.s.ramp_up));
            } else { res.push(ln.to_string()); }
        }
        res.join("\n") + "\n"
    }
    pub fn atc_base(&self) -> String {
        let a = self.atc_files();
        let base = if a.is_empty() { "program".to_string() } else { name_stem(&self.files[a[0]].name) };
        base + "-ATC"
    }
    pub fn rapids_base(name: &str) -> String { name_stem(name) + "-Rapids" }

    /// One row per program in the ATC order, for the ATC view.
    pub fn atc_rows(&self) -> Vec<AtcRow> {
        let order = self.atc_files();
        let n = order.len();
        order.iter().enumerate().map(|(k, &idx)| {
            let t = self.out_for(idx);
            let ls: Vec<&str> = t.trim_end().split('\n').collect();
            let m6_at = ls.iter().position(|l| !find_codes(split_line(l).0, 'M', &|d| is_zeros_then(d, "6")).is_empty());
            let m6 = m6_at.map(|i| ls[i].trim().to_string()).unwrap_or_default();
            let pick = self.pickup_line();
            let prev = match m6_at {
                Some(i) if i > 0 => ls[i - 1].trim().to_string(),
                Some(_) if k > 0 => pick,
                _ => String::new(),
            };
            let ramps = ls.iter().filter(|l| has_s_word(split_line(l).0)).count();
            AtcRow { pos: k + 1, tool: self.files[idx].tool, name: self.files[idx].name.clone(), lines: ls.len(), m6, prev, ramps, last: k + 1 == n }
        }).collect()
    }

    /// What the Text view shows: every output line, and whether it was changed by the program.
    pub fn display_marked(&self) -> Vec<(String, bool)> {
        let t = if self.show_combined() { self.atc_text_mark(true) }
            else if self.files.is_empty() { String::new() }
            else { self.out_for_mark(self.cur, true) };
        let combined = self.show_combined();
        t.lines().map(|l| match l.strip_prefix(MARK) {
            Some(r) => (r.to_string(), true),
            None => {
                // In a combined ATC program every tool change (M6 / M06) is highlighted too.
                let m6 = combined && !find_codes(split_line(l).0, 'M', &|d| is_zeros_then(d, "6")).is_empty();
                (l.to_string(), m6)
            }
        }).collect()
    }

    /// The Text view follows the selected program: an ATC program shows the combined file, any other shows its own output.
    pub fn show_combined(&self) -> bool {
        self.atc_files().len() > 1 && self.files.get(self.cur).map_or(false, |f| f.tc)
    }

    pub fn display_text(&self) -> String {
        if self.show_combined() { self.atc_text() }
        else if self.files.is_empty() { String::new() }
        else { self.out_for(self.cur) }
    }

    /// (found, applied, time saved text, lines)
    pub fn stats(&self) -> (usize, usize, String, usize) {
        let group = self.atc_files();
        let idxs: Vec<usize> = if self.show_combined() { group } else if self.files.is_empty() { vec![] } else { vec![self.cur] };
        let (mut found, mut applied, mut saved, mut lines) = (0, 0, 0.0, 0);
        for i in idxs {
            let f = &self.files[i];
            let rapids = || f.cands.iter().filter(|c| c.kind != "Retract");
            found += rapids().count(); applied += rapids().filter(|c| !f.rejected.contains(&c.i)).count(); lines += f.lines.len();
            saved += rapids().filter(|c| !f.rejected.contains(&c.i)).map(|c| c.saved).sum::<f64>();
        }
        (found, applied, if self.custom_f() > 0.0 { fmt_time(saved) } else { "\u{2014}".into() }, lines)
    }

    pub fn atc_note(&self) -> String {
        let a = self.atc_files();
        if a.len() > 1 {
            let order: Vec<String> = a.iter().map(|&i| format!("T{} {}", self.files[i].tool, self.files[i].name)).collect();
            format!("Automatic toolchange: {}", order.join("  ->  "))
        } else if a.len() == 1 { "Automatic toolchange: check at least one more file to build the combined -ATC file.".into() }
        else { String::new() }
    }
}

/// folder/base.nc, or folder/base (2).nc ... if it exists.
pub fn unique_path(folder: &std::path::Path, base: &str) -> std::path::PathBuf {
    let mut n = 1;
    loop {
        let name = if n > 1 { format!("{} ({}).nc", base, n) } else { format!("{}.nc", base) };
        let p = folder.join(name);
        if !p.exists() { return p; }
        n += 1;
    }
}

pub fn read_text(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(), // Latin-1 fallback
    })
}

pub fn settings_path() -> std::path::PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    std::path::PathBuf::from(base).join("rapid_restore_settings.txt")
}
/// The user's Desktop folder (falls back to the home folder, then empty).
pub fn default_desktop() -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from);
    match home {
        Some(h) => { let d = h.join("Desktop"); if d.is_dir() { d.display().to_string() } else { h.display().to_string() } }
        None => String::new(),
    }
}

/// Saved settings; the save location starts on the Desktop until the user sets one.
pub fn load_settings() -> Settings {
    let mut s = std::fs::read_to_string(settings_path()).map(|t| Settings::from_text(&t)).unwrap_or_default();
    if s.save_dir.is_empty() { s.save_dir = default_desktop(); }
    s
}
pub fn save_settings(s: &Settings) { let _ = std::fs::write(settings_path(), s.to_text()); }
