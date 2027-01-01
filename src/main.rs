//! fst-downgrade: make newer FL Studio .fst presets load in older versions.
use std::{env, fs, io::{self, Write}, path::{Path, PathBuf}};

type Res<T> = Result<T, String>;
const STRIP: [u8; 4] = [28, 37, 41, 42]; // small events that broke loading in FL 20

struct Event<'a> { id: u8, raw: &'a [u8], data: &'a [u8] }
struct Fst<'a> { head: &'a [u8], events: Vec<Event<'a>>, tail: &'a [u8] }

fn take(b: &[u8], pos: usize, n: usize) -> Res<&[u8]> {
    pos.checked_add(n).and_then(|end| b.get(pos..end)).ok_or_else(|| "file is truncated or damaged".into())
}
fn le32(b: &[u8]) -> usize { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize }

fn parse(b: &[u8]) -> Res<Fst<'_>> {
    if take(b, 0, 4)? != b"FLhd" { return Err("not an FL Studio preset".into()); }
    let dt = 8usize.saturating_add(le32(take(b, 4, 4)?));
    if take(b, dt, 4)? != b"FLdt" { return Err("FLdt chunk is missing".into()); }
    let len = le32(take(b, dt + 4, 4)?);
    let body = take(b, dt + 8, len)?;
    let (mut pos, mut events) = (0, Vec::new());
    while pos < body.len() {
        let start = pos;
        let id = body[pos];
        pos += 1;
        let size = match id {
            0..=63 => 1,
            64..=127 => 2,
            128..=191 => 4,
            _ => {
                let (mut size, mut shift) = (0usize, 0);
                loop {
                    let byte = take(body, pos, 1)?[0];
                    pos += 1;
                    size |= usize::from(byte & 0x7f) << shift;
                    if byte & 0x80 == 0 { break size; }
                    shift += 7;
                    if shift > 28 { return Err("bad event length".into()); }
                }
            }
        };
        let data = take(body, pos, size)?;
        pos += size;
        events.push(Event { id, raw: &body[start..pos], data });
    }
    Ok(Fst { head: &b[..dt + 4], events, tail: &b[dt + 8 + len..] })
}

fn utf16(d: &[u8]) -> bool { d.len() >= 2 && d.len() % 2 == 0 && d[1] == 0 }
fn text(d: &[u8]) -> String {
    let s = if utf16(d) {
        String::from_utf16_lossy(&d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(d).into_owned()
    };
    s.chars().filter(|c| !c.is_control()).collect()
}
fn major(v: &str) -> u32 { v.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0) }
fn source_version(f: &Fst) -> String {
    f.events.iter().find(|e| e.id == 199).map_or(String::new(), |e| text(e.data))
}

/// Display names of the plugins, in slot order.
fn plugins(f: &Fst) -> Vec<String> {
    let (mut list, mut name) = (Vec::new(), String::new());
    for e in &f.events {
        match e.id {
            201 => name = text(e.data),
            203 if name == "Fruity Wrapper" => name = text(e.data),
            213 if !name.is_empty() => list.push(std::mem::take(&mut name)),
            _ => {}
        }
    }
    list
}

fn convert(f: &Fst, target: &str) -> Res<Vec<u8>> {
    let older = major(&source_version(f)) > major(target);
    let (mut body, mut wrapper, mut found) = (Vec::new(), false, false);
    for e in &f.events {
        if e.id == 201 { wrapper = text(e.data) == "Fruity Wrapper"; }
        match e.id {
            id if older && STRIP.contains(&id) => {}
            199 => {
                found = true;
                let mut d: Vec<u8> = if utf16(e.data) {
                    target.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
                } else {
                    target.bytes().chain([0]).collect()
                };
                // version strings are always shorter than 128 bytes
                body.extend([199, d.len() as u8]);
                body.append(&mut d);
            }
            159 => {
                let build = target.split('.').nth(3).and_then(|p| p.parse::<u32>().ok());
                match build {
                    Some(n) => { body.push(159); body.extend(n.to_le_bytes()); }
                    None => body.extend(e.raw),
                }
            }
            213 if older && wrapper && e.data.starts_with(&[11, 0, 0, 0]) => {
                let at = body.len() + e.raw.len() - e.data.len();
                body.extend(e.raw);
                body[at] = 10;
            }
            _ => body.extend(e.raw),
        }
    }
    if !found { return Err("no version information in this file".into()); }
    let len = u32::try_from(body.len()).map_err(|_| "file is too big")?;
    Ok([f.head, &len.to_le_bytes(), &body, f.tail].concat())
}

fn paint(code: &str, s: &str) -> String {
    // Classic Windows consoles print escape codes as garbage, Windows Terminal does not.
    let color = !cfg!(windows) || env::var_os("WT_SESSION").is_some();
    if color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.into() }
}

fn ask(q: &str) -> String {
    print!("{q} ");
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    let s = s.trim().trim_matches(|c| c == '"' || c == '\'');
    if cfg!(windows) { return s.into(); }
    // dragging into a Mac terminal adds backslashes before spaces and brackets
    let mut escaped = false;
    s.chars().filter(|&c| { escaped = c == '\\' && !escaped; !escaped }).collect()
}

fn valid(v: &str) -> bool {
    let p: Vec<&str> = v.split('.').collect();
    (3..=4).contains(&p.len()) && p.iter().all(|x| x.parse::<u32>().is_ok())
}

fn target_version(given: Option<String>) -> Res<String> {
    let cfg = env::current_exe().map_err(|e| e.to_string())?.with_file_name("fl-version.txt");
    let saved = fs::read_to_string(&cfg).ok().map(|s| s.trim().to_string()).filter(|s| valid(s));
    let (v, save) = match (given, saved) {
        (Some(v), _) => (v, true),
        (None, Some(v)) => (v, false),
        (None, None) => (ask("Your FL Studio version (Help > About), e.g. 20.8.3.1574:"), true),
    };
    if !valid(&v) { return Err(format!("'{v}' is not a version number")); }
    if save { let _ = fs::write(cfg, &v); }
    Ok(v)
}

fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let is_fst = name.ends_with(".fst") && !name.starts_with("._") && !name.contains("_downgraded");
            if entry.file_type().map_or(false, |t| t.is_dir()) || is_fst { collect(&p, out); }
        }
    } else {
        out.push(path.into());
    }
}

fn process_file(input: &Path, target: &str, inspect: bool) -> Res<()> {
    let bytes = fs::read(input).map_err(|e| e.to_string())?;
    let fst = parse(&bytes)?;
    let source = source_version(&fst);
    if inspect {
        println!("  saved in FL {source}");
        for (i, e) in fst.events.iter().enumerate() {
            println!("  {i:<4} id={:<4} {:>6} B", e.id, e.data.len());
        }
        return Ok(());
    }
    let nums = |v: &str| v.split('.').map(|p| p.parse().unwrap_or(0)).collect::<Vec<u32>>();
    if !source.is_empty() && nums(&source) <= nums(target) {
        println!("  {} already compatible (FL {source})", paint("32", "OK"));
        return Ok(());
    }
    let new = convert(&fst, target)?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let mut out = input.with_file_name(format!("{stem}_downgraded.fst"));
    let mut n = 2;
    while out.exists() {
        out = input.with_file_name(format!("{stem}_downgraded_{n}.fst"));
        n += 1;
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&out).map_err(|e| e.to_string())?;
    file.write_all(&new).map_err(|e| e.to_string())?;
    println!("  {} FL {source} -> {target}", paint("32", "DONE"));
    println!("  saved: {}", out.display());
    for p in plugins(&fst) { println!("    - {p}"); }
    Ok(())
}

fn run(interactive: bool, mut files: Vec<PathBuf>, fl: Option<String>, inspect: bool) -> Res<()> {
    println!("\n{}\n{}", paint("1;36", "  FST DOWNGRADE"), paint("2", "  newer FL Studio presets for older FL Studio"));
    let target = if inspect { String::new() } else { target_version(fl)? };
    if files.is_empty() && interactive {
        let p = ask("\nDrag a preset or a folder here and press Enter:");
        if !p.is_empty() { files.push(p.into()); }
    }
    let mut list = Vec::new();
    for f in &files { collect(f, &mut list); }
    if list.is_empty() { return Err("no .fst files given".into()); }
    let mut failed = 0;
    for f in &list {
        println!("\n{}", paint("1", &f.file_name().unwrap_or_default().to_string_lossy()));
        if let Err(e) = process_file(f, &target, inspect) {
            println!("  {} {e}", paint("31", "FAILED"));
            failed += 1;
        }
    }
    println!("\n{} processed, {failed} failed.", list.len());
    println!("If FL says a plugin is missing, install it. Plugin settings are not converted.");
    if failed > 0 { Err("some files failed".into()) } else { Ok(()) }
}

fn main() {
    let (mut files, mut fl, mut inspect) = (Vec::new(), None, false);
    let mut args = env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--inspect") => inspect = true,
            Some("--fl") => fl = args.next().map(|v| v.to_string_lossy().into_owned()),
            Some("-h" | "--help") => {
                println!("fst-downgrade [--fl 20.8.3.1574] [--inspect] [files or folders]");
                return;
            }
            _ => files.push(PathBuf::from(a)),
        }
    }
    // no flags: started by double click or drag and drop, so keep the window open
    let interactive = env::args_os().skip(1).all(|a| !a.to_string_lossy().starts_with('-'));
    let result = run(interactive, files, fl, inspect);
    if let Err(e) = &result { println!("{e}"); }
    if interactive { ask("\nPress Enter to close."); }
    if result.is_err() { std::process::exit(1); }
}
