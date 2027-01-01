use std::{env, fs, io::Write, path::{Path, PathBuf}, process};

const EV_BUILD: u8 = 159;
const EV_VERSION: u8 = 199;
const USAGE: &str = "Użycie:
  fst-downgrade --inspect PLIK.fst
  fst-downgrade --target-version 20.8.4.2576 PLIK.fst [--output NOWY.fst]";

type Res<T> = Result<T, String>;

struct Event<'a> {
    id: u8,
    offset: usize,   // pozycja w pliku
    raw: &'a [u8],   // całe zdarzenie: ID + długość + dane
    data: &'a [u8],
}

struct Fst<'a> {
    bytes: &'a [u8],
    format: u16,
    channels: u16,
    ppq: u16,
    len_pos: usize,  // pozycja pola długości FLdt
    end: usize,      // koniec danych FLdt
    events: Vec<Event<'a>>,
}

fn take(b: &[u8], pos: usize, n: usize) -> Res<&[u8]> {
    pos.checked_add(n)
        .and_then(|end| b.get(pos..end))
        .ok_or_else(|| format!("Plik ucięty lub uszkodzony przy offsecie {pos}"))
}
fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn u32le(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

fn parse(bytes: &[u8]) -> Res<Fst<'_>> {
    if take(bytes, 0, 4)? != b"FLhd" {
        return Err("Brak nagłówka FLhd: to nie jest plik .fst/.flp".into());
    }
    let hlen = u32le(take(bytes, 4, 4)?) as usize;
    if hlen < 6 { return Err("Za krótki chunk FLhd".into()); }
    let h = take(bytes, 8, hlen)?;

    let dt = 8 + hlen;
    if take(bytes, dt, 4)? != b"FLdt" { return Err("Brak chunka FLdt".into()); }
    let len = u32le(take(bytes, dt + 4, 4)?) as usize;
    let start = dt + 8;
    take(bytes, start, len)?;
    let end = start + len;
    let body = &bytes[..end];

    let mut events = Vec::new();
    let mut pos = start;
    while pos < end {
        let offset = pos;
        let id = body[pos];
        pos += 1;
        let size = match id {
            0..=63 => 1,
            64..=127 => 2,
            128..=191 => 4,
            _ => {
                // długość zmienna: 7 bitów na bajt, najmłodsze najpierw
                let (mut size, mut shift) = (0u64, 0);
                loop {
                    let byte = take(body, pos, 1)?[0];
                    pos += 1;
                    size |= u64::from(byte & 0x7f) << shift;
                    if byte & 0x80 == 0 { break; }
                    shift += 7;
                    if shift > 28 { return Err(format!("Błędna długość przy offsecie {offset}")); }
                }
                size as usize
            }
        };
        let data = take(body, pos, size)?;
        pos += size;
        events.push(Event { id, offset, raw: &body[offset..pos], data });
    }

    Ok(Fst {
        bytes,
        format: u16le(&h[0..2]),
        channels: u16le(&h[2..4]),
        ppq: u16le(&h[4..6]),
        len_pos: dt + 4,
        end,
        events,
    })
}

fn is_utf16(d: &[u8]) -> bool {
    d.len() >= 2 && d.len() % 2 == 0 && d[1] == 0
}

fn text(d: &[u8]) -> String {
    let s = if is_utf16(d) {
        let units: Vec<u16> = d.chunks_exact(2).map(u16le).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(d).into_owned()
    };
    s.trim_end_matches('\0').escape_debug().to_string()
}

fn name(id: u8) -> &'static str {
    match id {
        EV_BUILD => "numer builda FL",
        EV_VERSION => "wersja FL",
        201 => "wtyczka (nazwa wewnętrzna)",
        203 => "nazwa wyświetlana",
        212 => "ustawienia wrappera",
        213 => "stan wtyczki",
        _ => "",
    }
}

fn inspect(f: &Fst) {
    println!("Rozmiar: {} B", f.bytes.len());
    println!("FLhd: format=0x{:02X} kanały={} ppq={}", f.format, f.channels, f.ppq);
    println!("FLdt: {} B, {} zdarzeń\n", f.end - f.len_pos - 4, f.events.len());
    for e in &f.events {
        let preview = match e.id {
            0..=63 => e.data[0].to_string(),
            64..=127 => u16le(e.data).to_string(),
            128..=191 => u32le(e.data).to_string(),
            EV_VERSION | 192..=197 | 201 | 203 => text(e.data),
            _ => {
                let hex: Vec<String> = e.data.iter().take(12).map(|b| format!("{b:02X}")).collect();
                let mut s = hex.join(" ");
                if e.id == 213 && e.data.len() >= 4 {
                    s += &format!("  (pierwsze u32={})", u32le(e.data));
                }
                s
            }
        };
        println!("@{:<6} id={:<3} {:>6} B  {:<26} {}", e.offset, e.id, e.data.len(), name(e.id), preview);
    }
}

fn varint(mut n: usize, out: &mut Vec<u8>) {
    loop {
        let byte = (n & 0x7f) as u8;
        n >>= 7;
        out.push(if n > 0 { byte | 0x80 } else { byte });
        if n == 0 { break; }
    }
}

fn parse_version(v: &str) -> Res<Vec<u32>> {
    let parts: Result<Vec<u32>, _> = v.split('.').map(str::parse).collect();
    match parts {
        Ok(p) if (3..=4).contains(&p.len()) => Ok(p),
        _ => Err(format!("Zła wersja '{v}', oczekiwane np. 20.8.4 albo 20.8.4.2576")),
    }
}

fn convert(f: &Fst, target: &str) -> Res<Vec<u8>> {
    let parts = parse_version(target)?;
    let mut body = Vec::new();
    let mut found = false;

    for e in &f.events {
        if e.id == EV_VERSION {
            found = true;
            let mut data = Vec::new();
            if is_utf16(e.data) {
                for u in target.encode_utf16().chain([0]) { data.extend(u.to_le_bytes()); }
            } else {
                data.extend(target.bytes());
                data.push(0);
            }
            println!("Wersja FL: {} -> {target}", text(e.data));
            body.push(EV_VERSION);
            varint(data.len(), &mut body);
            body.extend(data);
        } else if e.id == EV_BUILD && parts.len() == 4 {
            println!("Build: {} -> {}", u32le(e.data), parts[3]);
            body.push(EV_BUILD);
            body.extend(parts[3].to_le_bytes());
        } else {
            body.extend_from_slice(e.raw);
        }
    }

    if !found {
        return Err("Brak zdarzenia wersji (ID 199): blokada wynika z czegoś innego, uruchom --inspect".into());
    }
    if parts.len() == 3 && f.events.iter().any(|e| e.id == EV_BUILD) {
        eprintln!("Uwaga: build (ID 159) bez zmian, podaj wersję z 4 członami.");
    }
    if parts[0] < 12 {
        eprintln!("Uwaga: FL starszy niż 12 może źle czytać teksty UTF-16 z nowszych plików.");
    }

    let len = u32::try_from(body.len()).map_err(|_| "Plik za duży".to_string())?;
    let mut out = f.bytes[..f.len_pos].to_vec();
    out.extend(len.to_le_bytes());
    out.extend(body);
    out.extend_from_slice(&f.bytes[f.end..]);
    Ok(out)
}

fn default_output(input: &Path) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    input.with_file_name(format!("{stem}_downgraded.fst"))
}

fn run() -> Res<()> {
    let (mut input, mut output, mut target, mut show) = (None, None, None, false);
    let mut args = env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--inspect") => show = true,
            Some("--target-version") => {
                let v = args.next().ok_or(USAGE)?;
                target = Some(v.into_string().map_err(|_| USAGE)?);
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or(USAGE)?)),
            Some("-h" | "--help") => { println!("{USAGE}"); return Ok(()); }
            Some(s) if s.starts_with('-') => return Err(USAGE.into()),
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            _ => return Err(USAGE.into()),
        }
    }
    let input = input.ok_or(USAGE)?;
    if !show && target.is_none() { return Err(USAGE.into()); }

    let bytes = fs::read(&input).map_err(|e| format!("Nie mogę odczytać {}: {e}", input.display()))?;
    let fst = parse(&bytes)?;
    if show { inspect(&fst); }

    if let Some(t) = target {
        let new = convert(&fst, &t)?;
        parse(&new)?; // kontrola spójności przed zapisem
        let out = output.unwrap_or_else(|| default_output(&input));
        // create_new: nigdy nie nadpisuje istniejącego pliku
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&out)
            .map_err(|e| format!("Nie mogę utworzyć {}: {e}", out.display()))?;
        file.write_all(&new).map_err(|e| format!("Błąd zapisu: {e}"))?;
        println!("Zapisano: {}", out.display());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        process::exit(1);
    }
}
