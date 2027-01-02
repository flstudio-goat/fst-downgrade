# fst-downgrade

Best-effort tools for preparing newer FL Studio `.fst` presets for an older FL Studio installation, including targets such as FL Studio 20.8.3. Preset events and plugin settings can change between FL versions; conversion does **not** guarantee that every preset or plugin will load or sound the same.

> **Warning:** Keep your original presets and test converted files in an empty FL Studio project. Plugin state may reset, fail to load, or be unavailable in the target version.

## Downloads

Choose the release asset for your system:

- Windows: `fst-downgrade-windows.exe`
- macOS Intel: `fst-downgrade-mac-intel.tar.gz`
- macOS Apple Silicon: `fst-downgrade-mac-arm.tar.gz`

The applications are unsigned. On macOS, Control-click the app and choose **Open**. On Windows, choose **More info**, then **Run anyway** if you trust the file.

## Command line

```text
fst-downgrade <file-or-folder>... [options]

Options:
  --fl <version>          Target version, for example 20.8.3.1574
  --profile <file>        Use a profile created with --learn
  --learn <FL folder>     Scan a local FL Studio installation and save a profile
  --learn <FL .app>       Scan an FL Studio macOS application bundle
  --profile-out <file>    Profile output (default: fl-profile.json)
  --inspect               List event IDs for the given preset(s); do not convert
  --dry-run               Show planned conversions without writing output
  --check-plugins         List VST, VST3, and AU plugins found in standard locations
  --drop-slot <number>    Explicitly remove a mixer plugin slot (repeatable)
  -o, --out <folder>      Output folder (default: ./downgraded)
  -h, --help              Show help
```

Folders are searched recursively. Dropping preset files or folders onto the executable passes them as command-line inputs on supported desktops. Converted files go into the output folder with their folder structure preserved; unchanged files are copied there too. The tool never overwrites source presets or existing output files.

Mixer plugin slots can be removed only by explicitly selecting them in the web app's safe mode or passing `--drop-slot <number>` on the CLI. The web app leaves safe mode off by default; with a loaded profile, only slots marked missing are initially selected. Uncertain and unknown slots are retained unless selected. Removal requires an unambiguous parsed block, preserves the slot's event 98 marker and global events 159/199, and reports malformed state before allowing its selected removal.

Example:

```sh
fst-downgrade "./My presets" --fl 20.8.3.1574 --dry-run
fst-downgrade "./My presets" --fl 20.8.3.1574 --profile fl-profile.json --out ./FL20
```

### Learn a local profile

`--learn` scans `.fst` files in the selected FL Studio folder or `.app` bundle. It records observed event IDs, plugin names, the largest observed settings version for each plugin, and Fruity Wrapper chunk IDs. It does not inspect installed plugin binaries or verify that FL Studio can load a preset.

```sh
fst-downgrade --learn "/Applications/FL Studio.app" --profile-out fl-profile.json
fst-downgrade "./My presets" --fl 20.8.3.1574 --profile fl-profile.json
```

Pass `--fl` with `--learn` if you want the profile to record the scanned FL version. The profile is local JSON; it contains observed preset metadata, not preset file contents.

On macOS and Windows, `--check-plugins` scans common system and user plugin folders for VST, VST3, and AU (macOS) bundles. When a preset uses Fruity Wrapper, the CLI also reports whether its displayed plugin name approximately matches a discovered install. This directory scan is best-effort: custom locations, aliases, and plugins with different bundle/file names may not be detected, and detection does not prove that FL Studio can load a plugin.

## Offline web app

Open [`index.html`](index.html) directly in a browser. It is a single-file app: there are no external scripts, fonts, services, or uploads. Switch the interface between English and Polish, drag in `.fst` files or a folder, see processing progress, filter by preset/plugin status or search name, inspect each preset's before/after event changes, export a privacy-conscious report, and download converted presets individually or together as a ZIP. The drop zone is keyboard accessible. Reports contain versions, plugin status, event IDs, and change actions only—not filenames, paths, or preset/plugin state data. Its optional safe mode is off by default and lets you choose mixer slots to remove; only missing slots are preselected when a profile is loaded. The target FL version, interface language, and saved profile are remembered in that browser's local storage.

The page uses browser APIs available in macOS 10.13-era browsers. Folder selection and folder drag-and-drop depend on browser support; individual `.fst` selection remains available. No browser compatibility matrix has been verified on physical macOS 10.13 systems.

### Screenshot

<!-- Screenshot placeholder: add a verified screenshot after browser QA. -->

## Conversion behavior and limits

- The output FL version is relabelled to the requested target; the build event is updated when the target includes a build number. For targets below FL 24, event 169 is removed and Fruity Parametric EQ 2 settings v8 are relabelled v7 only when the state matches the known 354-byte layout.
- When downgrading across FL major versions, the tool retains the existing legacy cleanup for events 28, 37, 41, and 42.
- Fruity Wrapper settings v11/v12 are relabelled v10 only when every chunk is known to the loaded profile (or the built-in conservative chunk set) and the chunk stream is well-formed. Unknown or malformed chunks are retained with a warning.
- Without a learned profile, the tool retains unknown events and reports plugin compatibility as unknown. With a profile, events not observed in the profile may be removed, except events 98, 159, 199, 201, 203, 212, and 213, which normal conversion always preserves. Explicitly selected safe-mode slots are the exception: their plugin block events are removed while their event 98 marker and global 159/199 events remain.
- Plugin reports use **ready** (observed in the target profile, not guaranteed), **may reset** (settings are newer or unreadable), **missing** (not observed in the profile), and **unknown** (no profile); each status includes an explanation.
- The tool does not translate arbitrary plugin settings, install missing plugins, or prove that a preset will sound identical. A profile is evidence about presets found during scanning, not a guarantee of compatibility.
- It is not affiliated with Image-Line.

### Tested plugins

This table stays empty until each plugin has been verified by opening converted presets in FL Studio.

| Plugin | Source FL | Target FL | Verification |
|---|---|---|---|

## Build and tests

Rust has no third-party crate dependencies. Node.js is used only for the browser-core parity tests and web bundle generation.

```sh
cargo test
cargo build --release
cargo build
node --test test/core.test.js
node scripts/build-web.js
```

The shared synthetic fixtures assert byte-for-byte identical output from the Rust CLI, the JavaScript core, and the converter embedded in `index.html`. Deterministic fuzz-style tests exercise every truncation of a valid preset and 512 random event streams in each implementation. CI runs the tests on Windows, macOS Intel, and an Apple Silicon cross-compile from macOS Intel.

## Credits and license

Compatibility research also consulted [cryst4lpepsi/fst-downgrader](https://github.com/cryst4lpepsi/fst-downgrader), Copyright (c) 2026 cryst4lpepsi, MIT licensed. No source code from that project is included here.

This project is distributed under the MIT License; see [LICENSE](LICENSE).
