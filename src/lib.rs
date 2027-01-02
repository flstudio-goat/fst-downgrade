use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, String>;

const PROTECTED_EVENTS: [u8; 7] = [98, 159, 199, 201, 203, 212, 213];
const LEGACY_STRIP_EVENTS: [u8; 4] = [28, 37, 41, 42];
const DEFAULT_WRAPPER_CHUNKS: [u32; 13] = [1, 2, 30, 31, 32, 50, 51, 52, 53, 54, 55, 56, 57];
const EQ2_STATE_SIZE: usize = 354;

#[derive(Clone, Debug)]
pub struct Event {
    pub id: u8,
    pub start: usize,
    pub end: usize,
    pub data_start: usize,
    pub data_end: usize,
    pub value: Option<u32>,
}

impl Event {
    pub fn data<'a>(&self, bytes: &'a [u8]) -> &'a [u8] {
        &bytes[self.data_start..self.data_end]
    }

    pub fn raw<'a>(&self, bytes: &'a [u8]) -> &'a [u8] {
        &bytes[self.start..self.end]
    }
}

#[derive(Clone, Debug)]
pub struct Preset {
    pub header_end: usize,
    pub data_start: usize,
    pub data_end: usize,
    pub format: u16,
    pub events: Vec<Event>,
}

pub fn parse(bytes: &[u8]) -> Result<Preset> {
    if bytes.get(0..4) != Some(b"FLhd") {
        return Err("This file is not an FL Studio preset.".into());
    }
    let header_len = read_u32(bytes, 4)? as usize;
    if header_len < 6 {
        return Err("The FLhd header is too short.".into());
    }
    let dt = 8usize.checked_add(header_len).ok_or("Invalid FLhd size.")?;
    if bytes.get(dt..dt + 4) != Some(b"FLdt") {
        return Err("The FLdt chunk is missing.".into());
    }
    let data_len = read_u32(bytes, dt + 4)? as usize;
    let data_start = dt.checked_add(8).ok_or("Invalid FLdt size.")?;
    let data_end = data_start
        .checked_add(data_len)
        .ok_or("Invalid FLdt size.")?;
    if data_end > bytes.len() {
        return Err(
            "This preset is incomplete or damaged (its size does not match its header).".into(),
        );
    }
    let format = u16::from_le_bytes([bytes[8], bytes[9]]);
    let mut events = Vec::new();
    let mut pos = data_start;
    while pos < data_end {
        let start = pos;
        let id = bytes[pos];
        pos += 1;
        let (value, event_data_start) = match id {
            0..=63 => {
                let v = *bytes.get(pos).ok_or("This preset ends inside an event.")?;
                pos += 1;
                (Some(u32::from(v)), pos - 1)
            }
            64..=127 => {
                let v = read_u16(bytes, pos)?;
                pos += 2;
                (Some(u32::from(v)), pos - 2)
            }
            128..=191 => {
                let v = read_u32(bytes, pos)?;
                pos += 4;
                (Some(v), pos - 4)
            }
            _ => {
                let mut n = 0usize;
                let mut shift = 0usize;
                loop {
                    let byte = *bytes
                        .get(pos)
                        .ok_or("This preset ends inside an event length.")?;
                    pos += 1;
                    n |= usize::from(byte & 0x7f)
                        .checked_shl(shift as u32)
                        .ok_or("Invalid event length.")?;
                    if byte & 0x80 == 0 {
                        break;
                    }
                    shift += 7;
                    if shift > 28 {
                        return Err("Invalid event length.".into());
                    }
                }
                let event_data_start = pos;
                let end = pos.checked_add(n).ok_or("Invalid event length.")?;
                if end > data_end {
                    return Err("This preset ends inside an event.".into());
                }
                pos = end;
                (None, event_data_start)
            }
        };
        if pos > data_end {
            return Err("This preset ends inside an event.".into());
        }
        events.push(Event {
            id,
            start,
            end: pos,
            data_start: event_data_start,
            data_end: pos,
            value,
        });
    }
    Ok(Preset {
        header_end: dt + 4,
        data_start,
        data_end,
        format,
        events,
    })
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16> {
    let b = bytes
        .get(at..at + 2)
        .ok_or("This preset ends inside an event.")?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32> {
    let b = bytes
        .get(at..at + 4)
        .ok_or("This preset ends inside an event.")?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_varint(mut n: usize, out: &mut Vec<u8>) {
    loop {
        let mut b = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
}

pub fn decode_text(data: &[u8]) -> String {
    if data.len() >= 2 && data.len() & 1 == 0 && data[1] == 0 {
        String::from_utf16_lossy(
            &data
                .chunks(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>(),
        )
        .trim_end_matches('\0')
        .to_string()
    } else {
        String::from_utf8_lossy(data)
            .trim_end_matches('\0')
            .to_string()
    }
}

fn encode_text(text: &str, utf16: bool) -> Vec<u8> {
    if utf16 {
        text.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    } else {
        text.bytes().chain([0]).collect()
    }
}

pub fn version_parts(version: &str) -> Result<Vec<u32>> {
    let parts: std::result::Result<Vec<u32>, _> = version.split('.').map(str::parse).collect();
    match parts {
        Ok(parts) if (3..=4).contains(&parts.len()) => Ok(parts),
        _ => Err(format!(
            "Invalid FL version '{version}'. Use e.g. 20.8.3.1574."
        )),
    }
}

fn is_older_than(from: &str, target: &str) -> bool {
    let parse = |s: &str| {
        s.split('.')
            .map(|x| x.parse::<u32>().unwrap_or(0))
            .chain(std::iter::repeat(0))
            .take(4)
            .collect::<Vec<_>>()
    };
    parse(from) > parse(target)
}

fn source_version(preset: &Preset, bytes: &[u8]) -> Option<String> {
    preset
        .events
        .iter()
        .find(|e| e.id == 199)
        .map(|e| decode_text(e.data(bytes)))
}

#[derive(Clone, Debug, Default)]
pub struct PluginProfile {
    pub internal: String,
    pub name: String,
    pub settings_version: Option<u32>,
    pub presets: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub schema_version: u32,
    pub fl_version: Option<String>,
    pub preset_count: u64,
    pub known_event_ids: BTreeSet<u8>,
    pub wrapper_chunk_ids: BTreeSet<u32>,
    pub plugins: BTreeMap<String, PluginProfile>,
}

impl Profile {
    pub fn to_json(&self) -> String {
        let ids = self
            .known_event_ids
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let chunks = self
            .wrapper_chunk_ids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let plugins = self
            .plugins
            .values()
            .map(|p| {
                format!(
                    "{{\"internal\":{},\"name\":{},\"settings_version\":{},\"presets\":{}}}",
                    json_string(&p.internal),
                    json_string(&p.name),
                    p.settings_version.map_or("null".into(), |v| v.to_string()),
                    p.presets
                )
            })
            .collect::<Vec<_>>()
            .join(",\n    ");
        format!(
            "{{\n  \"schema_version\": 1,\n  \"fl_version\": {},\n  \"preset_count\": {},\n  \"known_event_ids\": [{}],\n  \"wrapper_chunk_ids\": [{}],\n  \"plugins\": [\n    {}\n  ]\n}}\n",
            self.fl_version.as_deref().map_or("null".into(), json_string),
            self.preset_count, ids, chunks, plugins
        )
    }

    pub fn from_json(text: &str) -> Result<Self> {
        let value = JsonParser::new(text).parse()?;
        let root = value.object()?;
        let schema_version = root
            .get("schema_version")
            .and_then(JsonValue::u32)
            .unwrap_or(0);
        if schema_version != 1 {
            return Err("Unsupported profile schema_version (expected 1).".into());
        }
        let mut profile = Profile {
            schema_version,
            fl_version: root
                .get("fl_version")
                .and_then(JsonValue::string)
                .map(str::to_string),
            preset_count: root
                .get("preset_count")
                .and_then(JsonValue::u64)
                .unwrap_or(0),
            ..Profile::default()
        };
        for value in root
            .get("known_event_ids")
            .ok_or("Profile is missing known_event_ids.")?
            .array()?
        {
            let id = value.u32().ok_or("Profile event IDs must be integers.")?;
            profile
                .known_event_ids
                .insert(u8::try_from(id).map_err(|_| "Profile event ID is out of range.")?);
        }
        for value in root
            .get("wrapper_chunk_ids")
            .ok_or("Profile is missing wrapper_chunk_ids.")?
            .array()?
        {
            profile.wrapper_chunk_ids.insert(
                value
                    .u32()
                    .ok_or("Profile wrapper chunk IDs must be integers.")?,
            );
        }
        if let Some(values) = root.get("plugins") {
            for value in values.array()? {
                let object = value.object()?;
                let internal = object
                    .get("internal")
                    .and_then(JsonValue::string)
                    .ok_or("Profile plugin is missing internal.")?
                    .to_string();
                let name = object
                    .get("name")
                    .and_then(JsonValue::string)
                    .unwrap_or(&internal)
                    .to_string();
                let settings_version = object.get("settings_version").and_then(JsonValue::u32);
                let presets = object.get("presets").and_then(JsonValue::u64).unwrap_or(0);
                profile.plugins.insert(
                    internal.clone(),
                    PluginProfile {
                        internal,
                        name,
                        settings_version,
                        presets,
                    },
                );
            }
        }
        Ok(profile)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plugin {
    pub internal: String,
    pub name: String,
    pub slot: Option<u32>,
    pub slot_range: Option<(usize, usize)>,
    pub slot_removable: bool,
    pub slot_issue: Option<String>,
    pub settings_version: Option<u32>,
    pub status: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Conversion {
    pub output: Vec<u8>,
    pub from_version: String,
    pub to_version: String,
    pub kind: &'static str,
    pub plugins: Vec<Plugin>,
    pub removed_ids: Vec<u8>,
    pub changes: Vec<EventChange>,
    pub wrappers_fixed: usize,
    pub settings_fixed: usize,
    pub warnings: Vec<String>,
    pub changed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EventChange {
    pub event_index: usize,
    pub event_id: u8,
    pub action: &'static str,
    pub before: String,
    pub after: Option<String>,
}

fn describe_event_data(id: u8, data: &[u8]) -> String {
    match id {
        0..=63 if !data.is_empty() => format!("{}", data[0]),
        64..=127 if data.len() >= 2 => {
            format!("{}", u16::from_le_bytes([data[0], data[1]]))
        }
        128..=191 if data.len() >= 4 => {
            format!("{}", u32::from_le_bytes(data[..4].try_into().unwrap()))
        }
        199 | 201 | 203 => decode_text(data),
        _ => {
            let hex = data
                .iter()
                .take(12)
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "{} bytes [{}{}]",
                data.len(),
                hex,
                if data.len() > 12 { " …" } else { "" }
            )
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstalledPlugin {
    pub name: String,
    pub format: &'static str,
}

pub fn platform_plugin_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if cfg!(target_os = "macos") {
        paths.extend([
            PathBuf::from("/Library/Audio/Plug-Ins/VST"),
            PathBuf::from("/Library/Audio/Plug-Ins/VST3"),
            PathBuf::from("/Library/Audio/Plug-Ins/Components"),
        ]);
        if let Some(home) = std::env::var_os("HOME") {
            let root = PathBuf::from(home).join("Library/Audio/Plug-Ins");
            paths.extend([root.join("VST"), root.join("VST3"), root.join("Components")]);
        }
    } else if cfg!(windows) {
        for variable in ["COMMONPROGRAMFILES", "COMMONPROGRAMFILES(X86)"] {
            if let Some(base) = std::env::var_os(variable) {
                let base = PathBuf::from(base);
                paths.extend([base.join("VST3"), base.join("VST")]);
            }
        }
        for variable in ["PROGRAMFILES", "PROGRAMFILES(X86)"] {
            if let Some(base) = std::env::var_os(variable) {
                paths.extend([
                    PathBuf::from(&base).join("VstPlugins"),
                    PathBuf::from(base).join("Steinberg/VstPlugins"),
                ]);
            }
        }
        if let Some(app_data) = std::env::var_os("APPDATA") {
            paths.extend([
                PathBuf::from(&app_data).join("VST"),
                PathBuf::from(app_data).join("VST3"),
            ]);
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            paths.extend([
                PathBuf::from(&home).join("Documents/VSTPlugins"),
                PathBuf::from(home).join("Documents/VST3"),
            ]);
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

pub fn scan_plugin_paths(paths: &[PathBuf]) -> Result<Vec<InstalledPlugin>> {
    fn walk(
        path: &Path,
        found: &mut BTreeMap<(String, &'static str), InstalledPlugin>,
    ) -> Result<()> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        if metadata.file_type().is_symlink() {
            return Ok(());
        }
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let format = match extension.to_ascii_lowercase().as_str() {
            "dll" => Some("VST"),
            "vst" => Some("VST"),
            "vst3" => Some("VST3"),
            "component" => Some("AU"),
            _ => None,
        };
        if let Some(format) = format {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if !name.is_empty() {
                found
                    .entry((name.to_ascii_lowercase(), format))
                    .or_insert_with(|| InstalledPlugin {
                        name: name.to_string(),
                        format,
                    });
            }
            if metadata.is_dir() {
                return Ok(());
            }
        }
        if metadata.is_dir() {
            let entries = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            for entry in entries {
                let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
                walk(&entry.path(), found)?;
            }
        }
        Ok(())
    }

    let mut found = BTreeMap::new();
    for path in paths {
        walk(path, &mut found)?;
    }
    Ok(found.into_values().collect())
}

pub fn installed_plugin_match<'a>(
    display_name: &str,
    installed: &'a [InstalledPlugin],
) -> Option<&'a InstalledPlugin> {
    fn normalized(value: &str) -> String {
        value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    }
    let wanted = normalized(display_name);
    if wanted.len() < 5 {
        return None;
    }
    installed.iter().find(|plugin| {
        let name = normalized(&plugin.name);
        name == wanted || name.len() >= 5 && (name.contains(&wanted) || wanted.contains(&name))
    })
}

fn collect_plugins(
    preset: &Preset,
    bytes: &[u8],
    profile: Option<&Profile>,
) -> Vec<(Plugin, usize)> {
    let mut found: Vec<(Plugin, usize)> = Vec::new();
    let mut current: Option<usize> = None;
    let mut block_start = None;
    let mut state_count = 0usize;
    let mut block_ambiguous = false;
    for (index, event) in preset.events.iter().enumerate() {
        match event.id {
            201 => {
                if let Some(previous) = current {
                    found[previous].0.slot_issue =
                        Some("another plugin began before this block ended".into());
                    block_ambiguous = true;
                }
                let internal = decode_text(event.data(bytes));
                let name = profile
                    .and_then(|p| p.plugins.get(&internal))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| internal.clone());
                found.push((
                    Plugin {
                        internal,
                        name,
                        ..Plugin::default()
                    },
                    index,
                ));
                current = Some(found.len() - 1);
                block_start = Some(index);
                state_count = 0;
            }
            203 if current.is_some() => {
                let name = decode_text(event.data(bytes));
                if !name.is_empty() {
                    found[current.unwrap()].0.name = name;
                }
            }
            213 if current.is_some() => {
                state_count += 1;
                let plugin = &mut found[current.unwrap()].0;
                if event.data_end - event.data_start >= 4 {
                    plugin.settings_version = read_u32(bytes, event.data_start).ok();
                }
            }
            98 if preset.format == 64 => {
                if let Some(i) = current.take() {
                    let plugin = &mut found[i].0;
                    plugin.slot = event.value.map(|v| v + 1);
                    if block_ambiguous {
                        plugin.slot_issue =
                            Some("another plugin began before this block ended".into());
                    } else if let Some(start) = block_start {
                        plugin.slot_range = Some((start, index));
                        plugin.slot_removable = true;
                        if state_count != 1
                            || preset.events[start..index]
                                .iter()
                                .filter(|item| item.id == 213)
                                .any(|item| item.data_end - item.data_start < 4)
                        {
                            plugin.slot_issue =
                                Some("expected exactly one readable plugin state event".into());
                        }
                    }
                }
                block_start = None;
                state_count = 0;
                block_ambiguous = false;
            }
            _ => {}
        }
    }
    if let Some(i) = current {
        found[i].0.slot_issue = Some("plugin block has no matching slot marker".into());
    }

    for (plugin, _) in &mut found {
        match profile {
            None => {
                plugin.status = "unknown".into();
                plugin.note =
                    "No learned target profile is loaded, so availability and settings compatibility are unknown.".into();
            }
            Some(profile) => match profile.plugins.get(&plugin.internal) {
                None => {
                    plugin.status = "missing".into();
                    plugin.note = format!("{} was not observed in the learned target presets; it may be unavailable or a third-party plugin.", plugin.name);
                }
                Some(known) => match (plugin.settings_version, known.settings_version) {
                    (Some(actual), Some(maximum)) if actual > maximum => {
                        plugin.status = "may_reset".into();
                        plugin.note = format!("Settings format {actual} is newer than the learned format {maximum}; settings may reset or fail to load.");
                    }
                    (None, _) => {
                        plugin.status = "may_reset".into();
                        plugin.note = "Could not read the plugin settings version.".into();
                    }
                    _ => {
                        plugin.status = "ready".into();
                        plugin.note = "This plugin and settings format were observed in the learned target presets; loading is not guaranteed.".into();
                    }
                },
            },
        }
        if let Some(issue) = &plugin.slot_issue {
            if !plugin.note.is_empty() {
                plugin.note.push(' ');
            }
            plugin.note.push_str("Safe removal unavailable: ");
            plugin.note.push_str(issue);
            plugin.note.push('.');
        }
    }
    found
}

fn wrapper_chunks_known(data: &[u8], known: &BTreeSet<u32>) -> bool {
    if data.len() < 4 {
        return false;
    }
    let mut offset = 4usize;
    while offset < data.len() {
        if data.len() - offset < 12 {
            return false;
        }
        let id = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
        let size64 = u64::from_le_bytes(data[offset + 4..offset + 12].try_into().unwrap());
        let Ok(size) = usize::try_from(size64) else {
            return false;
        };
        let Some(end) = offset.checked_add(12).and_then(|n| n.checked_add(size)) else {
            return false;
        };
        if end > data.len() || !known.contains(&id) {
            return false;
        }
        offset = end;
    }
    offset == data.len()
}

pub fn convert(bytes: &[u8], target: &str, profile: Option<&Profile>) -> Result<Conversion> {
    convert_with_slots(bytes, target, profile, &[])
}

pub fn convert_with_slots(
    bytes: &[u8],
    target: &str,
    profile: Option<&Profile>,
    drop_slots: &[u32],
) -> Result<Conversion> {
    let target_parts = version_parts(target)?;
    let preset = parse(bytes)?;
    let from = source_version(&preset, bytes).unwrap_or_else(|| "unknown".into());
    let newer = from != "unknown" && is_older_than(&from, target);
    let source_major = from
        .split('.')
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let legacy_strip = source_major > target_parts[0];
    let plugins_with_states = collect_plugins(&preset, bytes, profile);
    let kind = match preset.format {
        32 | 48 => "plugin",
        64 => "mixer",
        _ => "preset",
    };
    let mut warnings = Vec::new();
    if target_parts[0] < 12 {
        warnings
            .push("Targets older than FL 12 may not read UTF-16 text from newer presets.".into());
    }
    if target_parts.len() == 3 && preset.events.iter().any(|e| e.id == 159) {
        warnings
            .push("Target has no build number; the preset build event is left unchanged.".into());
    }
    let mut remove = BTreeSet::new();
    let mut wrappers_fixed = 0;
    let mut settings_fixed = 0;
    let version_event = preset.events.iter().find(|e| e.id == 199);
    if version_event.is_none() {
        return Err("This preset has no FL Studio version event (ID 199).".into());
    }
    let profile_events = profile.map(|p| &p.known_event_ids);
    let wrapper_known: BTreeSet<u32> = profile
        .map(|p| p.wrapper_chunk_ids.clone())
        .unwrap_or_else(|| DEFAULT_WRAPPER_CHUNKS.into_iter().collect());
    let plugin_event_to_index: BTreeMap<usize, usize> = {
        let mut result = BTreeMap::new();
        let mut current = None;
        let mut plugin_index = 0;
        for (i, event) in preset.events.iter().enumerate() {
            if event.id == 201 {
                current = Some(plugin_index);
                plugin_index += 1;
            } else if event.id == 213 {
                if let Some(index) = current {
                    result.insert(i, index);
                }
            } else if event.id == 98 && preset.format == 64 {
                current = None;
            }
        }
        result
    };

    let fix_eq = target_parts[0] < 24;
    let mut drop_events = BTreeMap::new();
    for slot in drop_slots {
        let mut found = false;
        for (plugin, _) in &plugins_with_states {
            if plugin.slot == Some(*slot) {
                found = true;
                if let Some((start, end)) = plugin.slot_range.filter(|_| plugin.slot_removable) {
                    if let Some(issue) = &plugin.slot_issue {
                        warnings.push(format!(
                            "Slot {slot} state appears malformed ({issue}); removing it because this slot was explicitly selected."
                        ));
                    }
                    for (index, event) in preset.events.iter().enumerate().take(end).skip(start) {
                        if !matches!(event.id, 159 | 199) {
                            drop_events.insert(index, *slot);
                        }
                    }
                } else {
                    warnings.push(format!(
                        "Slot {slot} was not removed because its plugin block boundaries are ambiguous."
                    ));
                }
                break;
            }
        }
        if !found {
            warnings.push(format!(
                "Slot {slot} was not removed because it could not be identified in this preset."
            ));
        }
    }

    let needs_event_cleanup = fix_eq && preset.events.iter().any(|e| e.id == 169);
    let needs_eq_fix = fix_eq
        && plugins_with_states
            .iter()
            .any(|(p, _)| p.internal == "Fruity Parametric EQ 2" && p.settings_version == Some(8));
    let has_unknown = profile_events.is_some_and(|known| {
        preset.events.iter().any(|e| {
            !known.contains(&e.id) && !PROTECTED_EVENTS.contains(&e.id) && !(fix_eq && e.id == 169)
        })
    });
    let needs_legacy_cleanup = legacy_strip
        && preset
            .events
            .iter()
            .any(|e| LEGACY_STRIP_EVENTS.contains(&e.id));
    let should_convert = newer
        || needs_event_cleanup
        || needs_eq_fix
        || has_unknown
        || needs_legacy_cleanup
        || !drop_events.is_empty();
    if !should_convert {
        return Ok(Conversion {
            output: bytes.to_vec(),
            from_version: from.clone(),
            to_version: from,
            kind,
            plugins: plugins_with_states.into_iter().map(|p| p.0).collect(),
            removed_ids: vec![],
            changes: vec![],
            wrappers_fixed: 0,
            settings_fixed: 0,
            warnings,
            changed: false,
        });
    }

    let version_utf16 = version_event.unwrap().data(bytes).get(1) == Some(&0)
        && version_event.unwrap().data(bytes).len() & 1 == 0;
    let mut body = Vec::new();
    let mut found_version = false;
    let mut changes = Vec::new();
    for (i, event) in preset.events.iter().enumerate() {
        if let Some(slot) = drop_events.get(&i) {
            remove.insert(event.id);
            changes.push(EventChange {
                event_index: i,
                event_id: event.id,
                action: "removed",
                before: format!(
                    "slot {slot}: {}",
                    describe_event_data(event.id, event.data(bytes))
                ),
                after: None,
            });
            continue;
        }
        if legacy_strip && LEGACY_STRIP_EVENTS.contains(&event.id) {
            remove.insert(event.id);
            changes.push(EventChange {
                event_index: i,
                event_id: event.id,
                action: "removed",
                before: describe_event_data(event.id, event.data(bytes)),
                after: None,
            });
            continue;
        }
        if event.id == 169 && fix_eq {
            remove.insert(event.id);
            changes.push(EventChange {
                event_index: i,
                event_id: event.id,
                action: "removed",
                before: describe_event_data(event.id, event.data(bytes)),
                after: None,
            });
            continue;
        }
        if let Some(known) = profile_events {
            if !known.contains(&event.id) && !PROTECTED_EVENTS.contains(&event.id) {
                if event.id == 169 && fix_eq {
                    continue;
                }
                remove.insert(event.id);
                changes.push(EventChange {
                    event_index: i,
                    event_id: event.id,
                    action: "removed",
                    before: describe_event_data(event.id, event.data(bytes)),
                    after: None,
                });
                continue;
            }
        }
        match event.id {
            199 => {
                found_version = true;
                let data = encode_text(target, version_utf16);
                let before = describe_event_data(event.id, event.data(bytes));
                let after = describe_event_data(event.id, &data);
                if before != after {
                    changes.push(EventChange {
                        event_index: i,
                        event_id: event.id,
                        action: "changed",
                        before,
                        after: Some(after),
                    });
                }
                body.push(199);
                put_varint(data.len(), &mut body);
                body.extend(data);
            }
            159 if target_parts.len() == 4 => {
                let data = target_parts[3].to_le_bytes();
                let before = describe_event_data(event.id, event.data(bytes));
                let after = describe_event_data(event.id, &data);
                if before != after {
                    changes.push(EventChange {
                        event_index: i,
                        event_id: event.id,
                        action: "changed",
                        before,
                        after: Some(after),
                    });
                }
                body.push(159);
                body.extend(data);
            }
            213 => {
                let data = event.data(bytes);
                let plugin_index = plugin_event_to_index.get(&i).copied();
                let plugin = plugin_index
                    .and_then(|j| plugins_with_states.get(j))
                    .map(|p| &p.0);
                let mut raw = event.raw(bytes).to_vec();
                if fix_eq
                    && plugin.is_some_and(|p| p.internal == "Fruity Parametric EQ 2")
                    && plugin.unwrap().settings_version == Some(8)
                {
                    if data.len() == EQ2_STATE_SIZE {
                        let at = raw.len() - data.len();
                        put_u32(&mut raw, at, 7);
                        settings_fixed += 1;
                    } else {
                        warnings.push("Parametric EQ 2 settings are v8 but do not match the known 354-byte layout; left unchanged.".into());
                    }
                }
                if let Some(plugin) = plugin {
                    if plugin.internal == "Fruity Wrapper"
                        && matches!(plugin.settings_version, Some(11 | 12))
                    {
                        if wrapper_chunks_known(data, &wrapper_known) {
                            let at = raw.len() - data.len();
                            put_u32(&mut raw, at, 10);
                            wrappers_fixed += 1;
                        } else {
                            warnings.push("Fruity Wrapper v11/v12 contains unknown or malformed chunks; version was not relabelled.".into());
                        }
                    }
                }
                if raw.as_slice() != event.raw(bytes) {
                    changes.push(EventChange {
                        event_index: i,
                        event_id: event.id,
                        action: "changed",
                        before: describe_event_data(event.id, data),
                        after: Some(describe_event_data(
                            event.id,
                            &raw[raw.len() - data.len()..],
                        )),
                    });
                }
                body.extend(raw);
            }
            _ => body.extend(event.raw(bytes)),
        }
    }
    if !found_version {
        return Err("This preset has no FL Studio version event (ID 199).".into());
    }
    let body_len = u32::try_from(body.len()).map_err(|_| "Preset is too large.")?;
    let mut output =
        Vec::with_capacity(preset.header_end + 4 + body.len() + bytes.len() - preset.data_end);
    output.extend_from_slice(&bytes[..preset.header_end]);
    output.extend(body_len.to_le_bytes());
    output.extend(body);
    output.extend_from_slice(&bytes[preset.data_end..]);
    Ok(Conversion {
        output,
        from_version: from,
        to_version: target.into(),
        kind,
        plugins: plugins_with_states.into_iter().map(|p| p.0).collect(),
        removed_ids: remove.into_iter().collect(),
        changes,
        wrappers_fixed,
        settings_fixed,
        warnings,
        changed: true,
    })
}

pub fn learn_profile(files: &[Vec<u8>], fl_version: Option<String>) -> Result<Profile> {
    let mut builder = ProfileBuilder::new(fl_version);
    for bytes in files {
        builder.observe(bytes)?;
    }
    builder.finish()
}

pub struct ProfileBuilder {
    profile: Profile,
}

impl ProfileBuilder {
    pub fn new(fl_version: Option<String>) -> Self {
        Self {
            profile: Profile {
                schema_version: 1,
                fl_version,
                ..Profile::default()
            },
        }
    }

    pub fn observe(&mut self, bytes: &[u8]) -> Result<()> {
        let preset = parse(bytes)?;
        self.profile.preset_count += 1;
        for event in &preset.events {
            self.profile.known_event_ids.insert(event.id);
        }
        let mut internal: Option<String> = None;
        for event in &preset.events {
            match event.id {
                201 => {
                    let id = decode_text(event.data(bytes));
                    self.profile
                        .plugins
                        .entry(id.clone())
                        .or_insert_with(|| PluginProfile {
                            internal: id.clone(),
                            name: id.clone(),
                            ..PluginProfile::default()
                        });
                    internal = Some(id);
                }
                203 if internal.as_deref() == Some("Fruity Wrapper") => {
                    let name = decode_text(event.data(bytes));
                    if let Some(id) = internal.as_ref() {
                        self.profile.plugins.get_mut(id).unwrap().name = name;
                    }
                }
                213 => {
                    if let Some(id) = internal.as_ref() {
                        if event.data_end - event.data_start >= 4 {
                            let version = read_u32(bytes, event.data_start)?;
                            let item = self.profile.plugins.get_mut(id).unwrap();
                            item.presets += 1;
                            if item.settings_version.is_none_or(|v| version > v) {
                                item.settings_version = Some(version);
                            }
                            if id == "Fruity Wrapper" {
                                let mut offset = 4usize;
                                while offset + 12 <= event.data(bytes).len() {
                                    let data = event.data(bytes);
                                    let chunk = u32::from_le_bytes(
                                        data[offset..offset + 4].try_into().unwrap(),
                                    );
                                    let size = u64::from_le_bytes(
                                        data[offset + 4..offset + 12].try_into().unwrap(),
                                    );
                                    let Ok(size) = usize::try_from(size) else {
                                        break;
                                    };
                                    let Some(end) =
                                        offset.checked_add(12).and_then(|n| n.checked_add(size))
                                    else {
                                        break;
                                    };
                                    if end > data.len() {
                                        break;
                                    }
                                    self.profile.wrapper_chunk_ids.insert(chunk);
                                    offset = end;
                                }
                            }
                        }
                    }
                }
                98 if preset.format == 64 => internal = None,
                _ => {}
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Profile> {
        if self.profile.preset_count == 0 {
            return Err("No valid .fst presets were found to learn from.".into());
        }
        Ok(self.profile)
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug)]
enum JsonValue {
    Null,
    Bool,
    Number(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn object(&self) -> Result<&BTreeMap<String, JsonValue>> {
        if let JsonValue::Object(v) = self {
            Ok(v)
        } else {
            Err("Profile must be a JSON object.".into())
        }
    }
    fn array(&self) -> Result<&[JsonValue]> {
        if let JsonValue::Array(v) = self {
            Ok(v)
        } else {
            Err("Profile field must be a JSON array.".into())
        }
    }
    fn string(&self) -> Option<&str> {
        if let JsonValue::String(v) = self {
            Some(v)
        } else {
            None
        }
    }
    fn u64(&self) -> Option<u64> {
        if let JsonValue::Number(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    fn u32(&self) -> Option<u32> {
        self.u64().and_then(|v| u32::try_from(v).ok())
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }
    fn parse(mut self) -> Result<JsonValue> {
        let value = self.value()?;
        self.ws();
        if self.pos != self.bytes.len() {
            return Err("Unexpected data after JSON profile.".into());
        }
        Ok(value)
    }
    fn ws(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.pos += 1;
        }
    }
    fn value(&mut self) -> Result<JsonValue> {
        self.ws();
        match self.bytes.get(self.pos) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(JsonValue::String(self.string()?)),
            Some(b'n') if self.word(b"null") => Ok(JsonValue::Null),
            Some(b't') if self.word(b"true") => Ok(JsonValue::Bool),
            Some(b'f') if self.word(b"false") => Ok(JsonValue::Bool),
            Some(b'0'..=b'9') => self.number(),
            _ => Err("Invalid JSON in profile.".into()),
        }
    }
    fn word(&mut self, word: &[u8]) -> bool {
        if self.bytes.get(self.pos..self.pos + word.len()) == Some(word) {
            self.pos += word.len();
            true
        } else {
            false
        }
    }
    fn object(&mut self) -> Result<JsonValue> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        loop {
            self.ws();
            if self.word(b"}") {
                return Ok(JsonValue::Object(map));
            }
            if self.bytes.get(self.pos) != Some(&b'"') {
                return Err("Invalid JSON object in profile.".into());
            }
            let key = self.string()?;
            self.ws();
            if !self.word(b":") {
                return Err("Expected ':' in JSON profile.".into());
            }
            let value = self.value()?;
            map.insert(key, value);
            self.ws();
            if self.word(b"}") {
                return Ok(JsonValue::Object(map));
            }
            if !self.word(b",") {
                return Err("Expected ',' in JSON profile.".into());
            }
        }
    }
    fn array(&mut self) -> Result<JsonValue> {
        self.pos += 1;
        let mut values = Vec::new();
        loop {
            self.ws();
            if self.word(b"]") {
                return Ok(JsonValue::Array(values));
            }
            values.push(self.value()?);
            self.ws();
            if self.word(b"]") {
                return Ok(JsonValue::Array(values));
            }
            if !self.word(b",") {
                return Err("Expected ',' in JSON profile array.".into());
            }
        }
    }
    fn string(&mut self) -> Result<String> {
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => match self.bytes.get(self.pos).copied() {
                    Some(b'"') => {
                        out.push('"');
                        self.pos += 1;
                    }
                    Some(b'\\') => {
                        out.push('\\');
                        self.pos += 1;
                    }
                    Some(b'/') => {
                        out.push('/');
                        self.pos += 1;
                    }
                    Some(b'b') => {
                        out.push('\x08');
                        self.pos += 1;
                    }
                    Some(b'f') => {
                        out.push('\x0c');
                        self.pos += 1;
                    }
                    Some(b'n') => {
                        out.push('\n');
                        self.pos += 1;
                    }
                    Some(b'r') => {
                        out.push('\r');
                        self.pos += 1;
                    }
                    Some(b't') => {
                        out.push('\t');
                        self.pos += 1;
                    }
                    Some(b'u') => {
                        self.pos += 1;
                        let hex = self
                            .bytes
                            .get(self.pos..self.pos + 4)
                            .ok_or("Invalid unicode escape.")?;
                        let digits =
                            std::str::from_utf8(hex).map_err(|_| "Invalid unicode escape.")?;
                        let code = u16::from_str_radix(digits, 16)
                            .map_err(|_| "Invalid unicode escape.")?;
                        self.pos += 4;
                        out.push(char::from_u32(u32::from(code)).ok_or("Invalid unicode escape.")?);
                    }
                    _ => return Err("Invalid escape in JSON profile.".into()),
                },
                0..=31 => return Err("Control character in JSON profile string.".into()),
                _ if b.is_ascii() => out.push(char::from(b)),
                _ => {
                    self.pos -= 1;
                    let tail = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| "Profile JSON is not UTF-8.")?;
                    let c = tail.chars().next().ok_or("Invalid UTF-8 in profile.")?;
                    self.pos += c.len_utf8();
                    out.push(c);
                }
            }
        }
        Err("Unterminated string in JSON profile.".into())
    }
    fn number(&mut self) -> Result<JsonValue> {
        let start = self.pos;
        while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
        }
        let number = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "Invalid number in profile.")?
            .parse()
            .map_err(|_| "Invalid number in profile.")?;
        Ok(JsonValue::Number(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        fn var_event(body: &mut Vec<u8>, id: u8, data: &[u8]) {
            body.push(id);
            put_varint(data.len(), body);
            body.extend(data);
        }
        let fields = include_str!("../test/fixtures/newer-eq2.txt")
            .lines()
            .filter_map(|line| line.split_once('='))
            .collect::<BTreeMap<_, _>>();
        let mut body = Vec::new();
        let version = format!("{}\0", fields["version"]);
        var_event(&mut body, 199, version.as_bytes());
        body.push(159);
        body.extend(fields["build"].parse::<u32>().unwrap().to_le_bytes());
        body.push(169);
        body.extend(
            fields["event"]
                .split(':')
                .nth(1)
                .unwrap()
                .parse::<u32>()
                .unwrap()
                .to_le_bytes(),
        );
        body.extend([28, 1]);
        var_event(
            &mut body,
            201,
            &fields["plugin"]
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        let mut state = vec![0; fields["settings_size"].parse().unwrap()];
        state[..4].copy_from_slice(
            &fields["settings_version"]
                .parse::<u32>()
                .unwrap()
                .to_le_bytes(),
        );
        var_event(&mut body, 213, &state);
        let mut output = b"FLhd".to_vec();
        output.extend(6u32.to_le_bytes());
        output.extend(fields["format"].parse::<u16>().unwrap().to_le_bytes());
        output.extend(1u16.to_le_bytes());
        output.extend(96u16.to_le_bytes());
        output.extend(b"FLdt");
        output.extend((body.len() as u32).to_le_bytes());
        output.extend(body);
        output
    }

    fn mixer_fixture() -> Vec<u8> {
        fn var_event(body: &mut Vec<u8>, id: u8, data: &[u8]) {
            body.push(id);
            put_varint(data.len(), body);
            body.extend(data);
        }
        let mut body = Vec::new();
        var_event(&mut body, 199, b"25.1.6.4997\0");
        body.push(159);
        body.extend(4997u32.to_le_bytes());
        body.extend([31, 7]);
        for (index, name) in ["Alpha", "Beta", "Gamma"].into_iter().enumerate() {
            var_event(
                &mut body,
                201,
                &name
                    .encode_utf16()
                    .chain([0])
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            );
            var_event(
                &mut body,
                203,
                &format!("{name} display")
                    .encode_utf16()
                    .chain([0])
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            );
            body.extend([155, 1, 0, 0, 0, 128, 2, 0, 0, 0, 41, 3]);
            var_event(&mut body, 212, &[index as u8, 0, 0, 0]);
            var_event(&mut body, 213, &[1, 0, 0, 0, 9]);
            body.extend([98, index as u8, 0]);
        }
        body.extend([30, 8]);
        let mut output = b"FLhd".to_vec();
        output.extend(6u32.to_le_bytes());
        output.extend(64u16.to_le_bytes());
        output.extend(1u16.to_le_bytes());
        output.extend(96u16.to_le_bytes());
        output.extend(b"FLdt");
        output.extend((body.len() as u32).to_le_bytes());
        output.extend(body);
        output
    }

    #[test]
    fn parses_shared_fixture() {
        let bytes = fixture();
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.format, 48);
        assert!(parsed.events.iter().any(|e| e.id == 169));
        assert_eq!(parsed.data_end, bytes.len());
    }

    #[test]
    fn strips_event_169_and_relabels_eq2_only_for_pre_24_targets() {
        let bytes = fixture();
        let result = convert(&bytes, "20.8.3.1574", None).unwrap();
        assert_eq!(result.removed_ids, vec![28, 169]);
        assert_eq!(
            result
                .changes
                .iter()
                .map(|change| (change.event_index, change.event_id, change.action))
                .collect::<Vec<_>>(),
            vec![
                (0, 199, "changed"),
                (1, 159, "changed"),
                (2, 169, "removed"),
                (3, 28, "removed"),
                (5, 213, "changed")
            ]
        );
        assert_eq!(result.changes[0].before, "25.1.6.4997");
        assert_eq!(result.changes[0].after.as_deref(), Some("20.8.3.1574"));
        assert_eq!(result.settings_fixed, 1);
        let output = parse(&result.output).unwrap();
        assert!(!output.events.iter().any(|e| e.id == 169));
        let state = output.events.iter().find(|e| e.id == 213).unwrap();
        assert_eq!(read_u32(&result.output, state.data_start).unwrap(), 7);
        assert_eq!(
            convert(&bytes, "24.1.1.1", None).unwrap().removed_ids,
            vec![28]
        );
    }

    #[test]
    fn profile_round_trip_and_protected_ids() {
        let mut profile = Profile {
            schema_version: 1,
            fl_version: Some("20.8.3.1574".into()),
            ..Profile::default()
        };
        profile.known_event_ids.extend([98, 201, 213]);
        profile.wrapper_chunk_ids.insert(50);
        profile.plugins.insert(
            "EQ2".into(),
            PluginProfile {
                internal: "EQ2".into(),
                name: "Equalizer \"2\"".into(),
                settings_version: Some(7),
                presets: 3,
            },
        );
        let parsed = Profile::from_json(&profile.to_json()).unwrap();
        assert_eq!(parsed.plugins["EQ2"].name, "Equalizer \"2\"");
        assert!(parsed.known_event_ids.contains(&213));
    }

    #[test]
    fn wrapper_requires_every_chunk_to_be_known_and_exactly_bounded() {
        let known: BTreeSet<u32> = [1, 2].into_iter().collect();
        let mut data = 12u32.to_le_bytes().to_vec();
        data.extend(1u32.to_le_bytes());
        data.extend(1u64.to_le_bytes());
        data.push(9);
        assert!(wrapper_chunks_known(&data, &known));
        data[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert!(!wrapper_chunks_known(&data, &known));
    }

    #[test]
    fn learns_event_plugin_and_settings_profile() {
        let profile = learn_profile(&[fixture()], Some("20.8.3.1574".into())).unwrap();
        assert_eq!(profile.preset_count, 1);
        assert!(profile.known_event_ids.contains(&169));
        assert_eq!(
            profile.plugins["Fruity Parametric EQ 2"].settings_version,
            Some(8)
        );
        assert_eq!(
            Profile::from_json(&profile.to_json())
                .unwrap()
                .fl_version
                .as_deref(),
            Some("20.8.3.1574")
        );
    }

    #[test]
    fn learned_profiles_never_remove_protected_events() {
        let mut profile = Profile {
            schema_version: 1,
            ..Profile::default()
        };
        profile.known_event_ids.extend([159, 199]);
        let converted = convert(&fixture(), "20.8.3.1574", Some(&profile)).unwrap();
        let events = parse(&converted.output).unwrap().events;
        for id in [159, 199, 201, 213] {
            assert!(
                events.iter().any(|event| event.id == id),
                "event {id} was removed"
            );
        }
    }

    #[test]
    fn safe_mode_drops_only_selected_slot_blocks_and_keeps_slot_markers() {
        let bytes = mixer_fixture();
        for slot in [1, 2, 3] {
            let result = convert_with_slots(&bytes, "20.8.3.1574", None, &[slot]).unwrap();
            let events = parse(&result.output).unwrap().events;
            assert_eq!(events.iter().filter(|event| event.id == 201).count(), 2);
            assert_eq!(
                events
                    .iter()
                    .filter(|event| event.id == 98)
                    .map(|event| event.value)
                    .collect::<Vec<_>>(),
                vec![Some(0), Some(1), Some(2)]
            );
            assert!(events.iter().any(|event| event.id == 31));
            assert!(events.iter().any(|event| event.id == 30));
            assert!(!result.removed_ids.contains(&98));
            for id in [201, 203, 212, 213, 155, 128, 41] {
                assert!(result
                    .changes
                    .iter()
                    .any(|change| change.event_id == id && change.action == "removed"));
            }
            assert_eq!(events.iter().filter(|event| event.id == 212).count(), 2);
        }
    }

    #[test]
    fn safe_mode_reports_malformed_or_ambiguous_slots_before_removing() {
        let mut malformed = mixer_fixture();
        let state = parse(&malformed)
            .unwrap()
            .events
            .into_iter()
            .find(|event| event.id == 213)
            .unwrap();
        malformed[state.start + 1] = 2;
        malformed.drain(state.data_start + 2..state.data_end);
        let size = u32::from_le_bytes(malformed[18..22].try_into().unwrap()) - 3;
        malformed[18..22].copy_from_slice(&size.to_le_bytes());
        let result = convert_with_slots(&malformed, "20.8.3.1574", None, &[1]).unwrap();
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.contains("appears malformed")));
        assert_eq!(
            parse(&result.output)
                .unwrap()
                .events
                .iter()
                .filter(|event| event.id == 201)
                .count(),
            2
        );

        let mut ambiguous = mixer_fixture();
        let marker = parse(&ambiguous)
            .unwrap()
            .events
            .into_iter()
            .find(|event| event.id == 98)
            .unwrap();
        ambiguous.drain(marker.start..marker.end);
        let size = u32::from_le_bytes(ambiguous[18..22].try_into().unwrap()) - 3;
        ambiguous[18..22].copy_from_slice(&size.to_le_bytes());
        let result = convert_with_slots(&ambiguous, "20.8.3.1574", None, &[2]).unwrap();
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.contains("boundaries are ambiguous")));
        assert_eq!(
            parse(&result.output)
                .unwrap()
                .events
                .iter()
                .filter(|event| event.id == 201)
                .count(),
            3
        );
    }

    #[test]
    fn parser_and_converter_do_not_panic_on_truncated_or_random_inputs() {
        let valid = fixture();
        for end in 0..valid.len() {
            let input = &valid[..end];
            assert!(std::panic::catch_unwind(|| {
                let _ = parse(input);
                let _ = convert(input, "20.8.3.1574", None);
            })
            .is_ok());
        }

        let mut state = 0xA341_316Cu32;
        for _ in 0..512 {
            let length = (state % 192) as usize;
            let mut input = b"FLhd".to_vec();
            input.extend(6u32.to_le_bytes());
            input.extend(64u16.to_le_bytes());
            input.extend(1u16.to_le_bytes());
            input.extend(96u16.to_le_bytes());
            input.extend(b"FLdt");
            input.extend((length as u32).to_le_bytes());
            for _ in 0..length {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                input.push(state as u8);
            }
            assert!(std::panic::catch_unwind(|| {
                let _ = parse(&input);
                let _ = convert(&input, "20.8.3.1574", None);
            })
            .is_ok());
        }
    }

    #[test]
    fn plugin_reports_use_the_four_documented_states() {
        let bytes = fixture();
        let report = |profile: Option<Profile>| {
            convert(&bytes, "20.8.3.1574", profile.as_ref())
                .unwrap()
                .plugins
                .remove(0)
        };
        assert_eq!(report(None).status, "unknown");

        let mut profile = Profile {
            schema_version: 1,
            ..Profile::default()
        };
        profile.plugins.insert(
            "Fruity Parametric EQ 2".into(),
            PluginProfile {
                internal: "Fruity Parametric EQ 2".into(),
                name: "Fruity Parametric EQ 2".into(),
                settings_version: Some(7),
                presets: 1,
            },
        );
        assert_eq!(report(Some(profile.clone())).status, "may_reset");
        profile
            .plugins
            .get_mut("Fruity Parametric EQ 2")
            .unwrap()
            .settings_version = Some(8);
        assert_eq!(report(Some(profile.clone())).status, "ready");
        profile.plugins.clear();
        assert_eq!(report(Some(profile)).status, "missing");
    }

    #[test]
    fn scans_vst_vst3_and_au_without_following_symlinks() {
        let root = std::env::temp_dir().join(format!(
            "fst-plugin-scan-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let plugin_root = root.join("plugins");
        let vst = plugin_root.join("VST/AnalogSynth.dll");
        let vst3 = plugin_root.join("VST3/RoomVerb.vst3/Contents");
        let au = plugin_root.join("Components/Filter.component/Contents");
        let external = root.join("external");
        std::fs::create_dir_all(vst.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&vst3).unwrap();
        std::fs::create_dir_all(&au).unwrap();
        std::fs::create_dir_all(&external).unwrap();
        std::fs::write(&vst, []).unwrap();
        std::fs::write(vst3.join("Info.plist"), []).unwrap();
        std::fs::write(au.join("Info.plist"), []).unwrap();
        std::fs::write(external.join("LinkedPlugin.dll"), []).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&external, plugin_root.join("linked")).unwrap();
        let found = scan_plugin_paths(std::slice::from_ref(&plugin_root)).unwrap();
        assert!(found.contains(&InstalledPlugin {
            name: "AnalogSynth".into(),
            format: "VST"
        }));
        assert!(found.contains(&InstalledPlugin {
            name: "RoomVerb".into(),
            format: "VST3"
        }));
        assert!(found.contains(&InstalledPlugin {
            name: "Filter".into(),
            format: "AU"
        }));
        assert!(!found.iter().any(|plugin| plugin.name == "LinkedPlugin"));
        assert_eq!(
            installed_plugin_match("Analog Synth", &found).map(|p| p.format),
            Some("VST")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wrapper_11_and_12_are_relabelled_only_for_fully_known_chunks() {
        fn make(wrapper_version: u32, chunk_ids: &[u32]) -> Vec<u8> {
            let mut body = Vec::new();
            let version = b"25.1.6.4997\0";
            body.push(199);
            put_varint(version.len(), &mut body);
            body.extend(version);
            body.push(159);
            body.extend(4997u32.to_le_bytes());
            for (id, name) in [(201, "Fruity Wrapper"), (203, "Example VST")] {
                body.push(id);
                let text: Vec<u8> = name
                    .encode_utf16()
                    .chain([0])
                    .flat_map(u16::to_le_bytes)
                    .collect();
                put_varint(text.len(), &mut body);
                body.extend(text);
            }
            let mut state = wrapper_version.to_le_bytes().to_vec();
            for id in chunk_ids {
                state.extend(id.to_le_bytes());
                state.extend(4u64.to_le_bytes());
                state.extend([0, 0, 0, 0]);
            }
            body.push(213);
            put_varint(state.len(), &mut body);
            body.extend(state);
            let mut preset = b"FLhd".to_vec();
            preset.extend(6u32.to_le_bytes());
            preset.extend(48u16.to_le_bytes());
            preset.extend(1u16.to_le_bytes());
            preset.extend(96u16.to_le_bytes());
            preset.extend(b"FLdt");
            preset.extend((body.len() as u32).to_le_bytes());
            preset.extend(body);
            preset
        }

        for version in [11, 12] {
            let converted = convert(&make(version, &[1, 2, 30]), "20.8.3.1574", None).unwrap();
            assert_eq!(converted.wrappers_fixed, 1);
            let event = parse(&converted.output)
                .unwrap()
                .events
                .into_iter()
                .find(|e| e.id == 213)
                .unwrap();
            assert_eq!(read_u32(&converted.output, event.data_start).unwrap(), 10);
        }
        let learned = learn_profile(&[make(12, &[1, 2, 30])], None).unwrap();
        assert_eq!(learned.wrapper_chunk_ids, [1, 2, 30].into_iter().collect());
        assert_eq!(learned.plugins["Fruity Wrapper"].settings_version, Some(12));
        let unknown = convert(&make(12, &[1, 99]), "20.8.3.1574", None).unwrap();
        assert_eq!(unknown.wrappers_fixed, 0);
        assert!(unknown
            .warnings
            .iter()
            .any(|warning| warning.contains("unknown or malformed")));
    }
}
