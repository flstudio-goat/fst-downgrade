# fst-downgrade

**Open newer FL Studio presets (.fst) in an older FL Studio.**
Helps when FL says a preset was saved in a newer version.

## Download
Get the file for your system from **Releases**.
- Windows: `fst-downgrade-windows.exe`
- Mac (Intel): `fst-downgrade-mac-intel.tar.gz`
- Mac (Apple Silicon): `fst-downgrade-mac-arm.tar.gz`

The apps are not signed. Mac: right-click, then Open. Windows: More info, then Run anyway.

## Use
1. Run the program.
2. Enter your FL Studio version (Help > About), only once.
3. Drag in a preset or a folder and press Enter.
4. Load the `_downgraded.fst` file in FL. Originals stay untouched.

## Limits
Experimental. Plugin settings are not converted and missing plugins are not added.
Test in an empty project.

## Report a problem
Open an issue with the FL versions, the plugins, the error text and the `--inspect` output.

## Build from source
    cargo build --release

Not affiliated with Image-Line.
