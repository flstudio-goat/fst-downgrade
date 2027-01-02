use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process,
};

use fst_downgrade::{
    convert_with_slots, installed_plugin_match, parse, platform_plugin_paths, scan_plugin_paths,
    version_parts, Profile, ProfileBuilder, Result,
};

const HELP: &str = "Usage: fst-downgrade <file or folder>... [options]

Converts FL Studio .fst presets to an older target version. Preset settings are
not universally convertible; warnings identify cases the tool cannot confirm.
Folders are scanned recursively and originals are never overwritten.

Options:
  --fl <version>          Target version, e.g. 20.8.3.1574
  --profile <file>        Use a profile created by --learn
  --learn <FL folder>     Learn installed event, plugin and wrapper formats
  --learn <FL .app>       Scan its Contents/Resources/FL/Presets folder
  --profile-out <file>    Profile output (default: fl-profile.json)
  --inspect               List event IDs for the given preset(s); do not convert
  --dry-run               Show planned conversions without writing output
  --check-plugins         List VST, VST3, and AU plugins found in standard locations
  --drop-slot <number>    Explicitly remove this mixer plugin slot (repeatable)
  -o, --out <folder>      Output folder (default: ./downgraded)
  -h, --help              Show this help

Learning reads local .fst files only. It does not inspect plugin binaries or
verify that FL Studio can load a preset.";

#[derive(Default)]
struct Args {
    inputs: Vec<PathBuf>,
    target: Option<String>,
    profile: Option<PathBuf>,
    learn: Option<PathBuf>,
    profile_out: PathBuf,
    profile_out_set: bool,
    output: PathBuf,
    inspect: bool,
    dry_run: bool,
    check_plugins: bool,
    drop_slots: Vec<u32>,
    help: bool,
}

fn parse_args(args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Args> {
    let mut parsed = Args {
        profile_out: PathBuf::from("fl-profile.json"),
        output: PathBuf::from("downgraded"),
        ..Args::default()
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => parsed.help = true,
            Some("--fl") => parsed.target = Some(next_text(&mut args, "--fl")?),
            Some("--profile") => {
                parsed.profile = Some(PathBuf::from(next_os(&mut args, "--profile")?))
            }
            Some("--learn") => parsed.learn = Some(PathBuf::from(next_os(&mut args, "--learn")?)),
            Some("--profile-out") => {
                parsed.profile_out = PathBuf::from(next_os(&mut args, "--profile-out")?);
                parsed.profile_out_set = true;
            }
            Some("-o" | "--out") => parsed.output = PathBuf::from(next_os(&mut args, "--out")?),
            Some("--inspect") => parsed.inspect = true,
            Some("--dry-run") => parsed.dry_run = true,
            Some("--check-plugins") => parsed.check_plugins = true,
            Some("--drop-slot") => {
                let value = next_text(&mut args, "--drop-slot")?;
                let slot = value
                    .parse::<u32>()
                    .ok()
                    .filter(|slot| *slot > 0)
                    .ok_or("--drop-slot requires a positive slot number.")?;
                parsed.drop_slots.push(slot);
            }
            Some(option) if option.starts_with('-') => {
                return Err(format!("Unknown option {option}. Run --help."))
            }
            _ => parsed.inputs.push(PathBuf::from(arg)),
        }
    }
    if parsed.learn.is_some() && !parsed.inputs.is_empty() {
        return Err("--learn takes an FL installation folder or .app, not preset inputs.".into());
    }
    if parsed.learn.is_none() && parsed.inputs.is_empty() && !parsed.help && !parsed.check_plugins {
        return Err(
            "Supply one or more preset files/folders, or use --learn <FL folder or .app>.".into(),
        );
    }
    if parsed.learn.is_none() && parsed.profile_out_set {
        return Err("--profile-out can only be used with --learn.".into());
    }
    if parsed.learn.is_some() && parsed.profile.is_some() {
        return Err("--profile cannot be used together with --learn.".into());
    }
    Ok(parsed)
}

fn next_os(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    option: &str,
) -> Result<std::ffi::OsString> {
    args.next()
        .ok_or_else(|| format!("{option} requires a value."))
}

fn next_text(args: &mut impl Iterator<Item = std::ffi::OsString>, option: &str) -> Result<String> {
    next_os(args, option)?
        .into_string()
        .map_err(|_| format!("{option} value must be valid UTF-8."))
}

fn walk_fst(path: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let metadata = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if metadata.file_type().is_symlink() {
        return Ok(());
    }
    if metadata.is_dir() {
        let entries = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
            walk_fst(&entry.path(), out)?;
        }
    } else if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fst"))
    {
        out.push(path.to_path_buf());
    }
    Ok(())
}

fn preset_roots(install: &Path) -> Vec<PathBuf> {
    let mut roots = vec![install.to_path_buf()];
    if install
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    {
        roots.insert(0, install.join("Contents/Resources/FL/Presets"));
        roots.insert(1, install.join("Contents/Resources/FL"));
        roots.insert(2, install.join("Contents/Resources"));
    } else {
        roots.insert(0, install.join("Data/Patches"));
        roots.insert(1, install.join("Presets"));
        roots.insert(2, install.join("Presets/Plugin database"));
    }
    roots
}

fn learn_from_install(
    install: &Path,
    fl_version: Option<String>,
    profile_out: &Path,
) -> Result<()> {
    let mut paths = Vec::new();
    for root in preset_roots(install) {
        if root.exists() {
            walk_fst(&root, &mut paths)?;
        }
    }
    paths.sort();
    paths.dedup();
    if paths.is_empty() {
        return Err(format!("No .fst files found under {}.", install.display()));
    }
    let mut builder = ProfileBuilder::new(fl_version);
    let mut failed = 0usize;
    for path in &paths {
        match fs::read(path) {
            Ok(bytes) => {
                if let Err(error) = builder.observe(&bytes) {
                    eprintln!("Skipping {}: {error}", path.display());
                    failed += 1;
                }
            }
            Err(error) => {
                eprintln!("Skipping {}: {error}", path.display());
                failed += 1;
            }
        }
    }
    let profile = builder.finish()?;
    write_new(profile_out, profile.to_json().as_bytes())?;
    println!(
        "Learned from {} presets; {} unreadable or invalid. Saved {}.",
        profile.preset_count,
        failed,
        profile_out.display()
    );
    println!(
        "This profile describes observed preset data; it does not prove plugin compatibility."
    );
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Cannot create {} without overwriting: {e}", path.display()))?;
    file.write_all(bytes)
        .map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

fn load_profile(path: Option<&Path>) -> Result<Option<Profile>> {
    path.map(|path| {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Profile::from_json(&text).map(Some)
    })
    .unwrap_or(Ok(None))
}

fn print_inspect(bytes: &[u8]) -> Result<()> {
    let preset = parse(bytes)?;
    println!("Format: {}  Events: {}", preset.format, preset.events.len());
    for event in &preset.events {
        println!(
            "  id={:<3} {:>6} B",
            event.id,
            event.data_end - event.data_start
        );
    }
    Ok(())
}

fn run_conversion(args: Args) -> Result<()> {
    let installed = match scan_plugin_paths(&platform_plugin_paths()) {
        Ok(installed) => installed,
        Err(error) => {
            eprintln!("Warning: installed plugin scan was incomplete: {error}");
            Vec::new()
        }
    };
    if args.check_plugins {
        if installed.is_empty() {
            println!("No VST, VST3, or AU plugins were found in standard locations.");
        } else {
            println!("Installed third-party plugins found in standard locations:");
            for plugin in &installed {
                println!("  {} ({})", plugin.name, plugin.format);
            }
        }
        if args.inputs.is_empty() {
            return Ok(());
        }
    }
    let target = args.target.as_deref().unwrap_or("20.8.3.1574");
    let profile = load_profile(args.profile.as_deref())?;
    let mut files = Vec::new();
    for input in &args.inputs {
        walk_fst(input, &mut files)?;
        if input.is_file()
            && input
                .extension()
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("fst"))
        {
            files.push(input.clone());
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err("No .fst files found.".into());
    }
    let mut converted = 0;
    let mut compatible = 0;
    let mut failed = 0;
    let mut inspected = 0;
    for source in &files {
        let relative = files_relative_path(&args.inputs, source);
        let result: Result<()> = (|| {
            let bytes = fs::read(source).map_err(|e| format!("{}: {e}", source.display()))?;
            if args.inspect {
                print_inspect(&bytes)?;
                inspected += 1;
                return Ok(());
            }
            let conversion =
                convert_with_slots(&bytes, target, profile.as_ref(), &args.drop_slots)?;
            for plugin in &conversion.plugins {
                if plugin.internal == "Fruity Wrapper" {
                    if let Some(installed) = installed_plugin_match(&plugin.name, &installed) {
                        eprintln!(
                            "  installed: {} ({}) was found; this does not verify its settings format.",
                            installed.name, installed.format
                        );
                    } else {
                        eprintln!(
                            "  missing: {} — no matching VST/VST3/AU was found in standard plugin locations.",
                            plugin.name
                        );
                    }
                }
                if plugin.status != "ready" {
                    eprintln!(
                        "  {}: {} — {}",
                        plugin.status.replace('_', " "),
                        plugin.name,
                        plugin.note
                    );
                }
            }
            for warning in &conversion.warnings {
                eprintln!("  warning: {warning}");
            }
            if conversion.changed {
                converted += 1;
            } else {
                compatible += 1;
            }
            println!(
                "  {} {} (FL {} -> {}){}",
                if conversion.changed {
                    "converted"
                } else {
                    "unchanged"
                },
                relative.display(),
                conversion.from_version,
                conversion.to_version,
                if args.dry_run { " [dry run]" } else { "" },
            );
            if !args.dry_run {
                let destination = args.output.join(&relative);
                write_new(&destination, &conversion.output)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            failed += 1;
            eprintln!("  failed {}: {error}", source.display());
        }
    }
    if args.inspect {
        println!("{inspected} preset(s) inspected.");
        if failed > 0 {
            return Err("One or more presets could not be inspected.".into());
        }
        return Ok(());
    }
    println!(
        "{converted} converted, {compatible} unchanged, {failed} failed.{}",
        if args.dry_run {
            " Nothing written."
        } else {
            ""
        }
    );
    if failed > 0 {
        Err("One or more presets could not be processed.".into())
    } else {
        Ok(())
    }
}

fn files_relative_path(inputs: &[PathBuf], file: &Path) -> PathBuf {
    for input in inputs {
        if input.is_dir() {
            if let Ok(rel) = file.strip_prefix(input) {
                return PathBuf::from(input.file_name().unwrap_or_default()).join(rel);
            }
        }
    }
    file.file_name()
        .map(PathBuf::from)
        .unwrap_or_else(|| file.to_path_buf())
}

fn run() -> Result<()> {
    let args = parse_args(env::args_os().skip(1))?;
    if args.help {
        println!("{HELP}");
        return Ok(());
    }
    if let Some(install) = args.learn {
        if let Some(version) = args.target.as_deref() {
            version_parts(version)?;
        }
        return learn_from_install(&install, args.target.clone(), &args.profile_out);
    }
    run_conversion(args)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("fst-downgrade-{unique}"))
    }

    #[test]
    fn parses_cli_options_and_rejects_missing_values() {
        assert_eq!(
            parse_args(["preset.fst", "--fl", "20.8.3"].map(Into::into))
                .unwrap()
                .inputs
                .len(),
            1
        );
        assert_eq!(
            parse_args(["preset.fst", "--drop-slot", "2", "--drop-slot", "4"].map(Into::into))
                .unwrap()
                .drop_slots,
            vec![2, 4]
        );
        assert!(parse_args(["preset.fst", "--drop-slot", "0"].map(Into::into)).is_err());
        assert!(parse_args(["--learn"].map(Into::into)).is_err());
        assert!(parse_args(["--unknown"].map(Into::into)).is_err());
        assert!(
            parse_args(["--check-plugins"].map(Into::into))
                .unwrap()
                .check_plugins
        );
        assert!(
            parse_args(["preset.fst", "--profile-out", "profile.json"].map(Into::into)).is_err()
        );
    }

    #[test]
    fn folder_walk_does_not_follow_symlinks() {
        let root = temp_dir();
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/a.fst"), b"").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("sub"), root.join("linked")).unwrap();
        let mut files = Vec::new();
        walk_fst(&root, &mut files).unwrap();
        assert_eq!(files.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }
}
