(function (root) {
  'use strict';

  var PROTECTED = { 98: true, 159: true, 199: true, 201: true, 203: true, 212: true, 213: true };
  var LEGACY_STRIP = { 28: true, 37: true, 41: true, 42: true };
  var DEFAULT_WRAPPER_CHUNKS = [1, 2, 30, 31, 32, 50, 51, 52, 53, 54, 55, 56, 57];
  var EQ2_SIZE = 354;

  function u32(bytes, offset) {
    if (offset < 0 || offset + 4 > bytes.length) throw new Error('Preset ends inside an event.');
    return (bytes[offset] | (bytes[offset + 1] << 8) | (bytes[offset + 2] << 16) | (bytes[offset + 3] << 24)) >>> 0;
  }
  function setU32(bytes, offset, value) {
    bytes[offset] = value & 255;
    bytes[offset + 1] = (value >>> 8) & 255;
    bytes[offset + 2] = (value >>> 16) & 255;
    bytes[offset + 3] = (value >>> 24) & 255;
  }
  function varint(value, out) {
    do {
      var b = value & 127;
      value = Math.floor(value / 128);
      out.push(b | (value ? 128 : 0));
    } while (value);
  }
  function decodeText(data) {
    var s = '', i;
    if (data.length >= 2 && data.length % 2 === 0 && data[1] === 0) {
      for (i = 0; i + 1 < data.length; i += 2) s += String.fromCharCode(data[i] | data[i + 1] << 8);
    } else if (typeof TextDecoder !== 'undefined') {
      s = new TextDecoder('utf-8').decode(data);
    } else {
      for (i = 0; i < data.length; i++) s += String.fromCharCode(data[i]);
    }
    return s.replace(/\0+$/, '');
  }
  function encodeText(text, utf16) {
    var out = [], i;
    if (utf16) {
      for (i = 0; i < text.length; i++) {
        var code = text.charCodeAt(i);
        out.push(code & 255, code >>> 8);
      }
      out.push(0, 0);
    } else {
      for (i = 0; i < text.length; i++) out.push(text.charCodeAt(i) & 255);
      out.push(0);
    }
    return out;
  }
  function parse(bytes) {
    if (bytes.length < 22 || String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]) !== 'FLhd') {
      throw new Error("This file is not an FL Studio preset.");
    }
    var headerLength = u32(bytes, 4), dt = 8 + headerLength;
    if (headerLength < 6 || dt + 8 > bytes.length || String.fromCharCode(bytes[dt], bytes[dt + 1], bytes[dt + 2], bytes[dt + 3]) !== 'FLdt') {
      throw new Error('The FLdt chunk is missing or invalid.');
    }
    var dataLength = u32(bytes, dt + 4), dataStart = dt + 8, dataEnd = dataStart + dataLength;
    if (dataEnd > bytes.length) throw new Error('This preset is incomplete or damaged (its size does not match its header).');
    var format = bytes[8] | bytes[9] << 8, events = [], offset = dataStart;
    while (offset < dataEnd) {
      var start = offset, id = bytes[offset++], value = null, eventDataStart;
      if (id < 64) {
        if (offset + 1 > dataEnd) throw new Error('Preset ends inside an event.');
        eventDataStart = offset; value = bytes[offset++];
      } else if (id < 128) {
        if (offset + 2 > dataEnd) throw new Error('Preset ends inside an event.');
        eventDataStart = offset; value = bytes[offset] | bytes[offset + 1] << 8; offset += 2;
      } else if (id < 192) {
        if (offset + 4 > dataEnd) throw new Error('Preset ends inside an event.');
        eventDataStart = offset; value = u32(bytes, offset); offset += 4;
      } else {
        var length = 0, multiplier = 1, byte, count = 0;
        do {
          if (offset >= dataEnd || count++ > 4) throw new Error('Invalid event length.');
          byte = bytes[offset++];
          length += (byte & 127) * multiplier;
          multiplier *= 128;
        } while (byte & 128);
        eventDataStart = offset;
        if (offset + length > dataEnd) throw new Error('Preset ends inside an event.');
        offset += length;
      }
      events.push({ id: id, start: start, end: offset, dataStart: eventDataStart, dataEnd: offset, value: value });
    }
    return { headerEnd: dt + 4, dataStart: dataStart, dataEnd: dataEnd, format: format, events: events };
  }
  function versionParts(version) {
    var bits = version.split('.'), out = [], i;
    if (bits.length < 3 || bits.length > 4) throw new Error("Invalid FL version '" + version + "'. Use e.g. 20.8.3.1574.");
    for (i = 0; i < bits.length; i++) {
      if (!/^\d+$/.test(bits[i])) throw new Error("Invalid FL version '" + version + "'. Use e.g. 20.8.3.1574.");
      var part = Number(bits[i]);
      if (part > 4294967295) throw new Error("Invalid FL version '" + version + "'. Use e.g. 20.8.3.1574.");
      out.push(part);
    }
    return out;
  }
  function isNewer(from, target) {
    var a = from.split('.'), b = target.split('.'), i, av, bv;
    for (i = 0; i < 4; i++) {
      av = Number(a[i] || 0); bv = Number(b[i] || 0);
      if (av !== bv) return av > bv;
    }
    return false;
  }
  function readString(bytes, event) {
    return decodeText(bytes.subarray(event.dataStart, event.dataEnd));
  }
  function knownPluginEvents(preset, bytes, profile) {
    var plugins = [], current = null, i, event, internal, plugin;
    for (i = 0; i < preset.events.length; i++) {
      event = preset.events[i];
      if (event.id === 201) {
        internal = readString(bytes, event);
        plugin = { internal: internal, name: internal, slot: null, settingsVersion: null, status: 'unknown', note: '' };
        if (profile && profile.plugins && profile.plugins[internal]) plugin.name = profile.plugins[internal].name || internal;
        plugins.push(plugin); current = plugin;
      } else if (event.id === 203 && current) {
        current.name = readString(bytes, event) || current.name;
      } else if (event.id === 213 && current) {
        if (event.dataEnd - event.dataStart >= 4) current.settingsVersion = u32(bytes, event.dataStart);
      } else if (event.id === 98 && preset.format === 64 && current) {
        current.slot = event.value + 1; current = null;
      }
    }
    for (i = 0; i < plugins.length; i++) {
      plugin = plugins[i];
      if (!profile) {
        plugin.note = 'No learned FL Studio profile loaded; plugin availability is unknown.';
      } else if (!profile.plugins || !profile.plugins[plugin.internal]) {
        plugin.status = 'missing';
        plugin.note = plugin.name + ' was not found in the learned FL Studio presets; it may be a third-party plugin.';
      } else {
        var maxVersion = profile.plugins[plugin.internal].settings_version;
        if (plugin.settingsVersion === null) {
          plugin.status = 'warn'; plugin.note = 'Could not read the plugin settings version.';
        } else if (maxVersion !== null && maxVersion !== undefined && plugin.settingsVersion > maxVersion) {
          plugin.status = 'warn';
          plugin.note = 'Settings format ' + plugin.settingsVersion + ' is newer than the learned format ' + maxVersion + '; settings may reset or fail to load.';
        } else {
          plugin.status = 'ok';
          plugin.note = 'Plugin and settings format were observed in the learned FL Studio presets.';
        }
      }
    }
    return plugins;
  }
  function wrapperKnown(data, ids) {
    if (data.length < 4) return false;
    var offset = 4;
    while (offset < data.length) {
      if (offset + 12 > data.length) return false;
      var id = u32(data, offset);
      var size = u32(data, offset + 4) + u32(data, offset + 8) * 4294967296;
      if (size > Number.MAX_SAFE_INTEGER || !ids[id] || offset + 12 + size > data.length) return false;
      offset += 12 + size;
    }
    return offset === data.length;
  }
  function learnProfile(files, flVersion) {
    var events = {}, wrappers = {}, plugins = {}, total = 0, i, j;
    for (i = 0; i < files.length; i++) {
      var bytes = files[i].bytes || files[i], preset = parse(bytes), current = null;
      total++;
      for (j = 0; j < preset.events.length; j++) {
        var event = preset.events[j], data = bytes.subarray(event.dataStart, event.dataEnd);
        events[event.id] = true;
        if (event.id === 201) {
          var internal = decodeText(data);
          if (!plugins[internal]) plugins[internal] = { internal: internal, name: internal, settings_version: null, presets: 0 };
          current = internal;
        } else if (event.id === 203 && current === 'Fruity Wrapper') {
          plugins[current].name = decodeText(data);
        } else if (event.id === 213 && current) {
          if (data.length >= 4) {
            var version = u32(data, 0), item = plugins[current];
            item.presets++;
            if (item.settings_version === null || version > item.settings_version) item.settings_version = version;
            if (current === 'Fruity Wrapper') {
              var offset = 4;
              while (offset + 12 <= data.length) {
                var id = u32(data, offset);
                var size = u32(data, offset + 4) + u32(data, offset + 8) * 4294967296;
                if (size > Number.MAX_SAFE_INTEGER || offset + 12 + size > data.length) break;
                wrappers[id] = true;
                offset += 12 + size;
              }
            }
          }
        } else if (event.id === 98 && preset.format === 64) {
          current = null;
        }
      }
    }
    if (!total) throw new Error('No valid .fst presets were found to learn from.');
    return {
      schema_version: 1,
      fl_version: flVersion || null,
      preset_count: total,
      known_event_ids: Object.keys(events).map(Number).sort(function (a, b) { return a - b; }),
      wrapper_chunk_ids: Object.keys(wrappers).map(Number).sort(function (a, b) { return a - b; }),
      plugins: Object.keys(plugins).sort().map(function (key) { return plugins[key]; })
    };
  }
  function convert(input, target, profile) {
    target = target || '20.8.3.1574';
    var targetVersion = versionParts(target), preset = parse(input), bytes = input;
    var versionEvent = null, i, e, from = 'unknown';
    for (i = 0; i < preset.events.length; i++) if (preset.events[i].id === 199) { versionEvent = preset.events[i]; from = readString(bytes, versionEvent); break; }
    if (!versionEvent) throw new Error('This preset has no FL Studio version event (ID 199).');
    var plugins = knownPluginEvents(preset, bytes, profile);
    var pluginForState = {}, current = -1;
    for (i = 0; i < preset.events.length; i++) {
      e = preset.events[i];
      if (e.id === 201) current++;
      else if (e.id === 213 && current >= 0) pluginForState[i] = current;
      else if (e.id === 98 && preset.format === 64) current = -1;
    }
    var isPre24 = targetVersion[0] < 24;
    var has169 = false, hasEq8 = false, unknown = false;
    for (i = 0; i < preset.events.length; i++) {
      e = preset.events[i];
      if (e.id === 169) has169 = true;
      if (e.id === 213 && pluginForState[i] !== undefined) {
        var p = plugins[pluginForState[i]];
        if (p && p.internal === 'Fruity Parametric EQ 2' && p.settingsVersion === 8) hasEq8 = true;
      }
      if (profile && profile.known_event_ids && !profile.known_event_ids[e.id] && !PROTECTED[e.id] && !(isPre24 && e.id === 169)) unknown = true;
    }
    var newer = from !== 'unknown' && isNewer(from, target);
    var sourceMajor = Number((from.split('.')[0] || 0));
    var legacyStrip = sourceMajor > targetVersion[0], hasLegacy = false;
    for (i = 0; i < preset.events.length; i++) if (legacyStrip && LEGACY_STRIP[preset.events[i].id]) hasLegacy = true;
    var needsChange = newer || isPre24 && (has169 || hasEq8) || unknown || hasLegacy;
    var kind = preset.format === 48 || preset.format === 32 ? 'plugin' : preset.format === 64 ? 'mixer' : 'preset';
    if (!needsChange) return {
      output: input.slice(), fromVersion: from, toVersion: from, kind: kind, plugins: plugins,
      removedIds: [], wrappersFixed: 0, settingsFixed: 0, warnings: [], changed: false
    };

    var wrapperIds = {};
    for (i = 0; i < DEFAULT_WRAPPER_CHUNKS.length; i++) wrapperIds[DEFAULT_WRAPPER_CHUNKS[i]] = true;
    if (profile && profile.wrapper_chunk_ids) {
      wrapperIds = {};
      for (i = 0; i < profile.wrapper_chunk_ids.length; i++) wrapperIds[profile.wrapper_chunk_ids[i]] = true;
    }
    var body = [], removed = {}, warnings = [], wrappersFixed = 0, settingsFixed = 0, foundVersion = false;
    if (targetVersion[0] < 12) warnings.push('Targets older than FL 12 may not read UTF-16 text from newer presets.');
    if (targetVersion.length === 3) {
      for (i = 0; i < preset.events.length; i++) if (preset.events[i].id === 159) {
        warnings.push('Target has no build number; the preset build event is left unchanged.');
        break;
      }
    }
    var versionData = bytes.subarray(versionEvent.dataStart, versionEvent.dataEnd);
    var versionIsUtf16 = versionData.length >= 2 && versionData.length % 2 === 0 && versionData[1] === 0;
    for (i = 0; i < preset.events.length; i++) {
      e = preset.events[i];
      if (legacyStrip && LEGACY_STRIP[e.id]) { removed[e.id] = true; continue; }
      if (isPre24 && e.id === 169) { removed[169] = true; continue; }
      if (profile && profile.known_event_ids && !profile.known_event_ids[e.id] && !PROTECTED[e.id]) {
        removed[e.id] = true; continue;
      }
      if (e.id === 199) {
        foundVersion = true;
        body.push(199);
        var vd = encodeText(target, versionIsUtf16);
        var lens = []; varint(vd.length, lens);
        body = body.concat(lens, vd);
      } else if (e.id === 159 && targetVersion.length === 4) {
        body.push(159, targetVersion[3] & 255, targetVersion[3] >>> 8 & 255, targetVersion[3] >>> 16 & 255, targetVersion[3] >>> 24 & 255);
      } else if (e.id === 213) {
        var raw = Array.prototype.slice.call(bytes.subarray(e.start, e.end));
        var stateIndex = pluginForState[i], statePlugin = stateIndex === undefined ? null : plugins[stateIndex];
        var stateData = bytes.subarray(e.dataStart, e.dataEnd), valueAt = raw.length - stateData.length;
        if (isPre24 && statePlugin && statePlugin.internal === 'Fruity Parametric EQ 2' && statePlugin.settingsVersion === 8) {
          if (stateData.length === EQ2_SIZE) {
            setU32(raw, valueAt, 7); settingsFixed++;
          } else warnings.push('Parametric EQ 2 settings are v8 but do not match the known 354-byte layout; left unchanged.');
        }
        if (statePlugin && statePlugin.internal === 'Fruity Wrapper' && (statePlugin.settingsVersion === 11 || statePlugin.settingsVersion === 12)) {
          if (wrapperKnown(stateData, wrapperIds)) { setU32(raw, valueAt, 10); wrappersFixed++; }
          else warnings.push('Fruity Wrapper v11/v12 contains unknown or malformed chunks; version was not relabelled.');
        }
        body = body.concat(raw);
      } else {
        body = body.concat(Array.prototype.slice.call(bytes.subarray(e.start, e.end)));
      }
    }
    if (!foundVersion) throw new Error('This preset has no FL Studio version event (ID 199).');
    var out = Array.prototype.slice.call(bytes.subarray(0, preset.headerEnd));
    var len = body.length;
    out.push(len & 255, len >>> 8 & 255, len >>> 16 & 255, len >>> 24 & 255);
    out = out.concat(body, Array.prototype.slice.call(bytes.subarray(preset.dataEnd)));
    var removedIds = Object.keys(removed).map(Number).sort(function (a, b) { return a - b; });
    return {
      output: new Uint8Array(out), fromVersion: from, toVersion: target, kind: kind,
      plugins: plugins, removedIds: removedIds, wrappersFixed: wrappersFixed,
      settingsFixed: settingsFixed, warnings: warnings, changed: true
    };
  }

  var api = { parse: parse, convert: convert, learnProfile: learnProfile, versionParts: versionParts };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.FstDowngrade = api;
}(typeof window !== 'undefined' ? window : this));
