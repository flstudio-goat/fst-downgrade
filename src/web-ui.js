(function () {
  'use strict';
  var input = document.getElementById('files');
  var profileInput = document.getElementById('profile-import');
  var profileVersionInput = document.getElementById('profile-version');
  var learnButton = document.getElementById('learn-profile');
  var saveProfileButton = document.getElementById('save-profile');
  var exportProfileButton = document.getElementById('export-profile');
  var profileStatus = document.getElementById('profile-status');
  var dropTitle = document.getElementById('drop-title');
  var targetInput = document.getElementById('target');
  var drop = document.getElementById('drop');
  var results = document.getElementById('results');
  var cards = document.getElementById('cards');
  var summary = document.getElementById('summary');
  var allButton = document.getElementById('download-all');
  var outputs = [];
  var profile = null;
  var profileDocument = null;
  var learningProfile = false;
  var savedTarget = '';
  try { savedTarget = localStorage.getItem('fst-downgrade-target') || ''; } catch (_) {}
  if (savedTarget) targetInput.value = savedTarget;
  try {
    var savedProfile = localStorage.getItem('fst-downgrade-profile');
    if (savedProfile) setProfile(JSON.parse(savedProfile), 'Saved profile loaded from this device.');
  } catch (_) {}

  function readFile(file, callback) {
    var reader = new FileReader();
    reader.onload = function () { callback(null, new Uint8Array(reader.result)); };
    reader.onerror = function () { callback(reader.error || new Error('Could not read file.')); };
    reader.readAsArrayBuffer(file);
  }
  function normalizeProfile(json) {
    var known = {}, plugins = {}, i;
    if (!json || json.schema_version !== 1 || !Array.isArray(json.known_event_ids) || !Array.isArray(json.plugins)) {
      throw new Error('Unsupported or invalid learned profile.');
    }
    for (i = 0; i < json.known_event_ids.length; i++) known[json.known_event_ids[i]] = true;
    for (i = 0; i < json.plugins.length; i++) plugins[json.plugins[i].internal] = json.plugins[i];
    return { known_event_ids: known, plugins: plugins, wrapper_chunk_ids: json.wrapper_chunk_ids || [] };
  }
  function setProfile(json, message) {
    profile = normalizeProfile(json);
    profileDocument = json;
    saveProfileButton.disabled = false;
    exportProfileButton.disabled = false;
    profileStatus.textContent = message;
  }
  learnButton.addEventListener('click', function () {
    learningProfile = !learningProfile;
    learnButton.setAttribute('aria-pressed', learningProfile ? 'true' : 'false');
    dropTitle.textContent = learningProfile ? 'Drop the FL Studio Presets folder to learn a profile' : 'Drop .fst files or a folder here';
  });
  saveProfileButton.addEventListener('click', function () {
    if (!profileDocument) return;
    try {
      localStorage.setItem('fst-downgrade-profile', JSON.stringify(profileDocument));
      profileStatus.textContent = 'Profile saved on this device.';
    } catch (error) {
      profileStatus.textContent = 'Could not save profile: ' + (error.message || String(error));
    }
  });
  exportProfileButton.addEventListener('click', function () {
    if (!profileDocument) return;
    download('fl-profile.json', new Blob([JSON.stringify(profileDocument, null, 2)], { type: 'application/json' }), 'application/json');
  });
  profileInput.addEventListener('change', function () {
    var file = profileInput.files && profileInput.files[0];
    if (!file) return;
    var reader = new FileReader();
    reader.onload = function () {
      try { setProfile(JSON.parse(reader.result), 'Imported CLI-compatible profile: ' + file.name); }
      catch (error) { profileStatus.textContent = 'Profile not loaded: ' + error.message; }
    };
    reader.onerror = function () { profileStatus.textContent = 'Could not read the profile file.'; };
    reader.readAsText(file);
  });
  targetInput.addEventListener('change', function () {
    try { localStorage.setItem('fst-downgrade-target', targetInput.value); } catch (_) {}
  });
  targetInput.addEventListener('blur', function () {
    try { localStorage.setItem('fst-downgrade-target', targetInput.value); } catch (_) {}
  });
  function text(parent, tag, value, className) {
    var element = document.createElement(tag);
    if (className) element.className = className;
    element.textContent = value;
    parent.appendChild(element);
    return element;
  }
  function download(name, data, mime) {
    var blob = new Blob([data], { type: mime || 'application/octet-stream' });
    var url = URL.createObjectURL(blob);
    var anchor = document.createElement('a');
    anchor.href = url; anchor.download = name; anchor.style.display = 'none';
    document.body.appendChild(anchor); anchor.click(); document.body.removeChild(anchor);
    setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
  }
  function baseName(name) { return name.replace(/^.*[\\/]/, ''); }
  function showCard(file, result, error) {
    var card = document.createElement('article');
    card.className = 'card';
    text(card, 'h2', baseName(file.name));
    if (error) {
      text(card, 'span', 'failed', 'badge failed');
      text(card, 'p', error.message || String(error));
      cards.appendChild(card);
      return;
    }
    text(card, 'span', result.changed ? 'converted' : 'unchanged', 'badge ' + (result.changed ? 'warn' : 'ok'));
    text(card, 'span', 'FL ' + result.fromVersion + ' → ' + result.toVersion, 'badge');
    if (result.removedIds.length) text(card, 'span', 'Removed event IDs: ' + result.removedIds.join(', '), 'badge warn');
    var i;
    for (i = 0; i < result.plugins.length; i++) {
      var plugin = result.plugins[i];
      var row = text(card, 'div', '', 'plugin');
      text(row, 'span', plugin.status + ' · ' + plugin.name, 'badge ' + plugin.status);
      if (plugin.note) text(row, 'p', plugin.note);
    }
    for (i = 0; i < result.warnings.length; i++) text(card, 'p', result.warnings[i], 'notice');
    var stem = baseName(file.name).replace(/\.fst$/i, '');
    var outName = result.changed ? stem + '_downgraded.fst' : baseName(file.name);
    outputs.push({ name: outName, archiveName: file.fstArchivePath || file.webkitRelativePath || outName, data: result.output });
    var actions = text(card, 'div', '', 'actions');
    var button = text(actions, 'button', result.changed ? 'Download converted preset' : 'Download preset');
    button.addEventListener('click', function () { download(outName, result.output); });
    cards.appendChild(card);
  }
  function processFiles(fileList) {
    var files = [], i, file;
    for (i = 0; i < fileList.length; i++) {
      file = fileList[i];
      if (/\.fst$/i.test(file.name)) files.push(file);
    }
    cards.innerHTML = ''; outputs = []; results.hidden = false;
    if (!files.length) { summary.textContent = 'No .fst files selected'; allButton.disabled = true; return; }
    if (learningProfile) {
      summary.textContent = 'Learning from ' + files.length + (files.length === 1 ? ' preset' : ' presets');
      var learnedBytes = [], leftToLearn = files.length, learnFailed = 0;
      files.forEach(function (current) {
        readFile(current, function (readError, bytes) {
          if (readError) {
            learnFailed++;
            showCard(current, null, readError);
          } else {
            try { learnedBytes.push(bytes); }
            catch (error) { learnFailed++; showCard(current, null, error); }
          }
          if (!--leftToLearn) {
            try {
              if (!learnedBytes.length) throw new Error('No readable presets to learn from.');
              profileDocument = FstDowngrade.learnProfile(learnedBytes, profileVersionInput.value.trim() || null);
              profile = normalizeProfile(profileDocument);
              saveProfileButton.disabled = false;
              exportProfileButton.disabled = false;
              profileStatus.textContent = 'Learned ' + profileDocument.preset_count + ' presets; profile is ready to save or export.';
              summary.textContent = 'Learned ' + profileDocument.preset_count + ' presets' + (learnFailed ? ' · ' + learnFailed + ' unreadable' : '');
            } catch (error) {
              profileStatus.textContent = 'Profile learning failed: ' + (error.message || String(error));
              summary.textContent = 'Profile learning failed';
            }
            allButton.disabled = true;
            learningProfile = false;
            learnButton.setAttribute('aria-pressed', 'false');
            dropTitle.textContent = 'Drop .fst files or a folder here';
          }
        });
      });
      return;
    }
    summary.textContent = 'Processing ' + files.length + (files.length === 1 ? ' preset' : ' presets');
    var pending = files.length, failed = 0, converted = 0;
    for (i = 0; i < files.length; i++) (function (current) {
      readFile(current, function (readError, bytes) {
        if (readError) { failed++; showCard(current, null, readError); }
        else {
          try {
            var result = FstDowngrade.convert(bytes, targetInput.value, profile);
            if (result.changed) converted++;
            showCard(current, result, null);
          } catch (error) { failed++; showCard(current, null, error); }
        }
        pending--;
        if (!pending) {
          summary.textContent = converted + ' converted · ' + (files.length - converted - failed) + ' unchanged · ' + failed + ' failed';
          allButton.disabled = outputs.length === 0;
        }
      });
    }(files[i]));
  }
  input.addEventListener('change', function () { processFiles(input.files || []); });
  function collectEntry(entry, done, files) {
    if (entry.isFile) {
      entry.file(function (file) {
        if (/\.fst$/i.test(file.name)) {
          file.fstArchivePath = String(entry.fullPath || file.name).replace(/^\/+/, '');
          files.push(file);
        }
        done();
      }, done);
    } else if (entry.isDirectory) {
      var reader = entry.createReader();
      var entries = [];
      function readBatch() {
        reader.readEntries(function (batch) {
          if (!batch.length) {
            var left = entries.length;
            if (!left) { done(); return; }
            entries.forEach(function (child) {
              collectEntry(child, function () { if (!--left) done(); }, files);
            });
            return;
          }
          entries = entries.concat(batch);
          readBatch();
        }, done);
      }
      readBatch();
    } else done();
  }
  drop.addEventListener('dragover', function (event) { event.preventDefault(); drop.className = 'over'; });
  drop.addEventListener('dragleave', function () { drop.className = ''; });
  drop.addEventListener('drop', function (event) {
    event.preventDefault(); drop.className = '';
    var items = event.dataTransfer.items, files = [], pending = 0, i;
    if (items && items.length && items[0].webkitGetAsEntry) {
      for (i = 0; i < items.length; i++) {
        var entry = items[i].webkitGetAsEntry();
        if (entry) {
          pending++;
          (function (rootEntry) {
            var rootName = rootEntry.name;
            var found = [];
            collectEntry(rootEntry, function () {
              for (var j = 0; j < found.length; j++) {
                if (!found[j].fstArchivePath) found[j].fstArchivePath = rootName + '/' + found[j].name;
                files.push(found[j]);
              }
              if (!--pending) processFiles(files);
            }, found);
          }(entry));
        }
      }
      if (!pending) processFiles(event.dataTransfer.files || []);
    } else processFiles(event.dataTransfer.files || []);
  });
  drop.addEventListener('keydown', function (event) {
    if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); input.click(); }
  });
  function crc32(bytes) {
    var crc = -1, i, j;
    for (i = 0; i < bytes.length; i++) {
      crc ^= bytes[i];
      for (j = 0; j < 8; j++) crc = (crc >>> 1) ^ (-(crc & 1) & 0xedb88320);
    }
    return (crc ^ -1) >>> 0;
  }
  function zip(files) {
    var local = [], central = [], offset = 0, i;
    function u16(a, n) { a.push(n & 255, n >>> 8 & 255); }
    function u32(a, n) { a.push(n & 255, n >>> 8 & 255, n >>> 16 & 255, n >>> 24 & 255); }
    function utf8(s) {
      if (window.TextEncoder) return Array.prototype.slice.call(new TextEncoder().encode(s));
      var encoded = unescape(encodeURIComponent(s)), out = [], i;
      for (i = 0; i < encoded.length; i++) out.push(encoded.charCodeAt(i));
      return out;
    }
    for (i = 0; i < files.length; i++) {
      var name = utf8(files[i].name), data = Array.prototype.slice.call(files[i].data), crc = crc32(data);
      var lh = [80,75,3,4]; u16(lh, 20); u16(lh, 0x0800); u16(lh, 0); u16(lh, 0); u16(lh, 0);
      u32(lh, crc); u32(lh, data.length); u32(lh, data.length); u16(lh, name.length); u16(lh, 0);
      local.push(new Uint8Array(lh.concat(name, data)));
      var ch = [80,75,1,2]; u16(ch, 20); u16(ch, 20); u16(ch, 0x0800); u16(ch, 0); u16(ch, 0); u16(ch, 0);
      u32(ch, crc); u32(ch, data.length); u32(ch, data.length); u16(ch, name.length); u16(ch, 0); u16(ch, 0);
      u16(ch, 0); u16(ch, 0); u32(ch, 0); u32(ch, offset);
      central.push(new Uint8Array(ch.concat(name)));
      offset += lh.length + name.length + data.length;
    }
    var directorySize = 0;
    for (i = 0; i < central.length; i++) directorySize += central[i].length;
    var end = [80,75,5,6]; u16(end, 0); u16(end, 0); u16(end, files.length); u16(end, files.length);
    u32(end, directorySize); u32(end, offset); u16(end, 0);
    return new Blob(local.concat(central, [new Uint8Array(end)]), { type: 'application/zip' });
  }
  allButton.addEventListener('click', function () {
    if (outputs.length) download('fst-downgrade.zip', zip(outputs), 'application/zip');
  });
}());
