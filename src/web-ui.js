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
  var languageButton = document.getElementById('language-toggle');
  var safeModeInput = document.getElementById('safe-mode');
  var targetInput = document.getElementById('target');
  var drop = document.getElementById('drop');
  var results = document.getElementById('results');
  var cards = document.getElementById('cards');
  var summary = document.getElementById('summary');
  var progressArea = document.getElementById('progress-area');
  var progressBar = document.getElementById('progress');
  var progressText = document.getElementById('progress-text');
  var searchInput = document.getElementById('filter-text');
  var conversionFilter = document.getElementById('conversion-filter');
  var pluginFilter = document.getElementById('plugin-filter');
  var filterEmpty = document.getElementById('filter-empty');
  var allButton = document.getElementById('download-all');
  var outputs = [];
  var safeModeRefreshers = [];
  var cardNodes = [];
  var processing = false;
  var profile = null;
  var profileDocument = null;
  var learningProfile = false;
  var language = 'en';
  var languageText = {
    en: {
      switchLabel: 'Switch to Polish', switchButton: 'Polski',
      targetLabel: 'Target FL Studio version', profileVersionLabel: 'Installed FL version for profile (optional)',
      learnButton: 'Learn profile from dropped presets folder', learnActive: 'Drop the FL Studio Presets folder to learn a profile',
      saveProfile: 'Save profile on this device', exportProfile: 'Export profile', importProfile: 'Import CLI profile',
      noProfile: 'No learned profile loaded.', dropTitle: 'Drop .fst files or a folder here',
      dropPrivacy: 'Files stay in this browser. Original presets are never changed.',
      choosePresets: 'Choose presets or a folder',
      warning: 'Preset conversion is best-effort. Plugin availability and state compatibility cannot be guaranteed; test outputs in an empty FL project.',
      localStatus: 'Processing runs only on this device.', downloadAll: 'Download all (.zip)',
      footer: 'No files or profile data are sent anywhere. This tool is not affiliated with Image-Line.',
      profileLoaded: 'Saved profile loaded from this device.', profileSaved: 'Profile saved on this device.',
      profileSaveFailed: 'Could not save profile: ', imported: 'Imported CLI-compatible profile: ',
      importFailed: 'Profile not loaded: ', readFailed: 'Could not read the profile file.',
      learned: 'Learned ', learnedEnd: ' presets; profile is ready to save or export.',
      learnFailed: 'Profile learning failed: ', learnNone: 'No readable presets to learn from.',
      converted: ' converted · ', unchanged: ' unchanged · ', failed: ' failed',
      processing: 'Processing ', presetOne: ' preset', presetMany: ' presets',
      noPresets: 'No .fst files selected', convert: 'converted', keep: 'unchanged',
      downloadPreset: 'Download converted preset', downloadOriginal: 'Download preset',
      removed: 'Removed event IDs: ', failedBadge: 'failed',
      eventChanges: 'Before / after events', noEventChanges: 'No event changes',
      eventLabel: 'Event ', eventId: ' · ID ', removedEvent: 'removed',
      arrow: ' → ',
      safeModeLabel: 'Enable safe mode (off by default)',
      safeModeHint: 'Choose plugin slots to remove. Only missing slots are preselected when a profile is loaded; may reset and unknown plugins stay.',
      removeSlot: 'Remove mixer slot ',
      removeUnavailable: 'This slot cannot be removed safely because its block boundaries are ambiguous.',
      malformedSlot: 'The plugin state appears malformed. Select this slot explicitly to remove it.',
      ambiguousSlot: 'The plugin block boundaries are ambiguous; this slot cannot be removed safely.',
      applySelected: 'Apply selected slot removals',
      applyHint: 'Selected slots are not removed until you press this button.',
      exportReport: 'Export report (no paths or preset data)',
      progressLabel: 'Processing progress',
      searchLabel: 'Search presets or plugins',
      conversionFilter: 'Conversion status', pluginFilter: 'Plugin status',
      filterAll: 'All presets', filterConverted: 'Converted', filterUnchanged: 'Unchanged', filterFailed: 'Failed',
      noFilterMatches: 'No presets match these filters.',
      progressCount: 'Processed ', progressOf: ' of ', progressDone: 'Processing complete.',
      status_ready: 'ready', status_may_reset: 'may reset', status_missing: 'missing', status_unknown: 'unknown',
      ready: 'Plugin and observed settings format appear compatible, but loading is not guaranteed.',
      may_reset: 'Settings may reset or fail to load in the target FL version.',
      missing: 'Plugin was not observed in the learned target profile; it may be unavailable.',
      unknown: 'No profile confirms plugin availability or settings compatibility.'
    },
    pl: {
      switchLabel: 'Switch to English', switchButton: 'English',
      targetLabel: 'Docelowa wersja FL Studio', profileVersionLabel: 'Wersja zainstalowanego FL (opcjonalnie)',
      learnButton: 'Ucz profil z upuszczonego folderu presetów', learnActive: 'Upuść folder Presets FL Studio, aby utworzyć profil',
      saveProfile: 'Zapisz profil na tym urządzeniu', exportProfile: 'Eksportuj profil', importProfile: 'Importuj profil CLI',
      noProfile: 'Nie wczytano profilu.', dropTitle: 'Upuść pliki .fst lub folder tutaj',
      dropPrivacy: 'Pliki pozostają w tej przeglądarce. Oryginały nie są zmieniane.',
      choosePresets: 'Wybierz presety lub folder',
      warning: 'Konwersja presetów jest eksperymentalna. Dostępność wtyczek i zgodność ustawień nie są gwarantowane; testuj w pustym projekcie FL.',
      localStatus: 'Przetwarzanie odbywa się tylko na tym urządzeniu.', downloadAll: 'Pobierz wszystko (.zip)',
      footer: 'Pliki ani profile nie są wysyłane. Narzędzie nie jest powiązane z Image-Line.',
      profileLoaded: 'Wczytano zapisany profil z tego urządzenia.', profileSaved: 'Zapisano profil na tym urządzeniu.',
      profileSaveFailed: 'Nie udało się zapisać profilu: ', imported: 'Zaimportowano profil zgodny z CLI: ',
      importFailed: 'Nie wczytano profilu: ', readFailed: 'Nie udało się odczytać pliku profilu.',
      learned: 'Nauczono na podstawie ', learnedEnd: ' presetów; profil można zapisać lub wyeksportować.',
      learnFailed: 'Nie udało się utworzyć profilu: ', learnNone: 'Brak czytelnych presetów do nauki.',
      converted: ' przekonwertowano · ', unchanged: ' bez zmian · ', failed: ' niepowodzeń',
      processing: 'Przetwarzanie ', presetOne: ' presetu', presetMany: ' presetów',
      noPresets: 'Nie wybrano plików .fst', convert: 'przekonwertowano', keep: 'bez zmian',
      downloadPreset: 'Pobierz przekonwertowany preset', downloadOriginal: 'Pobierz preset',
      removed: 'Usunięte identyfikatory zdarzeń: ', failedBadge: 'błąd',
      eventChanges: 'Zdarzenia przed / po', noEventChanges: 'Brak zmian zdarzeń',
      eventLabel: 'Zdarzenie ', eventId: ' · ID ', removedEvent: 'usunięto',
      arrow: ' → ',
      safeModeLabel: 'Włącz tryb bezpieczny (domyślnie wyłączony)',
      safeModeHint: 'Wybierz sloty wtyczek do usunięcia. Po wczytaniu profilu wstępnie zaznaczone są tylko brakujące wtyczki; „może zresetować” i nieznane pozostają.',
      removeSlot: 'Usuń slot miksera ',
      removeUnavailable: 'Nie można bezpiecznie usunąć tego slotu, ponieważ granice bloku są niejednoznaczne.',
      malformedSlot: 'Stan wtyczki może być uszkodzony. Zaznacz ten slot, aby go usunąć.',
      ambiguousSlot: 'Granice bloku wtyczki są niejednoznaczne; nie można bezpiecznie usunąć tego slotu.',
      applySelected: 'Zastosuj usuwanie wybranych slotów',
      applyHint: 'Wybrane sloty nie zostaną usunięte, dopóki nie naciśniesz tego przycisku.',
      exportReport: 'Eksportuj raport (bez ścieżek i danych presetu)',
      progressLabel: 'Postęp przetwarzania',
      searchLabel: 'Szukaj presetów lub wtyczek',
      conversionFilter: 'Status konwersji', pluginFilter: 'Status wtyczki',
      filterAll: 'Wszystkie presety', filterConverted: 'Przekonwertowano', filterUnchanged: 'Bez zmian', filterFailed: 'Błąd',
      noFilterMatches: 'Żaden preset nie pasuje do filtrów.',
      progressCount: 'Przetworzono ', progressOf: ' z ', progressDone: 'Przetwarzanie zakończone.',
      status_ready: 'gotowe', status_may_reset: 'może zresetować', status_missing: 'brak', status_unknown: 'nieznany',
      ready: 'Wtyczka i format ustawień zaobserwowano jako zgodne; wczytanie nie jest gwarantowane.',
      may_reset: 'Ustawienia mogą zostać zresetowane lub nie wczytać się w docelowej wersji FL.',
      missing: 'Wtyczki nie znaleziono w profilu docelowym; może być niedostępna.',
      unknown: 'Brak profilu potwierdzającego dostępność wtyczki lub zgodność ustawień.'
    }
  };
  try { if (localStorage.getItem('fst-downgrade-language') === 'pl') language = 'pl'; } catch (_) {}
  function tr(key) { return languageText[language][key] || languageText.en[key] || key; }
  function setLanguage(next) {
    language = next;
    document.documentElement.lang = language;
    Array.prototype.forEach.call(document.querySelectorAll('[data-i18n]'), function (element) {
      element.textContent = tr(element.getAttribute('data-i18n'));
    });
    languageButton.textContent = tr('switchButton');
    languageButton.setAttribute('aria-label', tr('switchLabel'));
    if (learningProfile) dropTitle.textContent = tr('learnActive');
    try { localStorage.setItem('fst-downgrade-language', language); } catch (_) {}
  }
  languageButton.addEventListener('click', function () { setLanguage(language === 'en' ? 'pl' : 'en'); });
  safeModeInput.addEventListener('change', function () {
    safeModeRefreshers.forEach(function (refresh) { refresh(); });
  });
  searchInput.addEventListener('input', applyFilters);
  conversionFilter.addEventListener('change', applyFilters);
  pluginFilter.addEventListener('change', applyFilters);
  setLanguage(language);
  var savedTarget = '';
  try { savedTarget = localStorage.getItem('fst-downgrade-target') || ''; } catch (_) {}
  if (savedTarget) targetInput.value = savedTarget;
  try {
    var savedProfile = localStorage.getItem('fst-downgrade-profile');
    if (savedProfile) setProfile(JSON.parse(savedProfile), tr('profileLoaded'));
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
    dropTitle.textContent = learningProfile ? tr('learnActive') : tr('dropTitle');
  });
  saveProfileButton.addEventListener('click', function () {
    if (!profileDocument) return;
    try {
      localStorage.setItem('fst-downgrade-profile', JSON.stringify(profileDocument));
      profileStatus.textContent = tr('profileSaved');
    } catch (error) {
      profileStatus.textContent = tr('profileSaveFailed') + (error.message || String(error));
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
      try { setProfile(JSON.parse(reader.result), tr('imported') + file.name); }
      catch (error) { profileStatus.textContent = tr('importFailed') + error.message; }
    };
    reader.onerror = function () { profileStatus.textContent = tr('readFailed'); };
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
  function updateProgress(completed, total) {
    progressBar.max = total || 1;
    progressBar.value = completed;
    progressText.textContent = completed >= total ? tr('progressDone') : tr('progressCount') + completed + tr('progressOf') + total;
  }
  function applyFilters() {
    var query = searchInput.value.toLowerCase(), conversion = conversionFilter.value, pluginStatus = pluginFilter.value;
    var visible = 0;
    cardNodes.forEach(function (card) {
      var matches = (!query || card.getAttribute('data-search').toLowerCase().indexOf(query) !== -1)
        && (conversion === 'all' || card.getAttribute('data-conversion') === conversion)
        && (pluginStatus === 'all' || (' ' + card.getAttribute('data-plugin-status') + ' ').indexOf(' ' + pluginStatus + ' ') !== -1);
      card.hidden = !matches;
      if (matches) visible++;
    });
    filterEmpty.hidden = !cardNodes.length || visible > 0;
  }
  function showCard(file, result, error, bytes) {
    var card = document.createElement('article');
    card.className = 'card';
    cardNodes.push(card);
    text(card, 'h2', baseName(file.name));
    if (error) {
      card.setAttribute('data-conversion', 'failed');
      card.setAttribute('data-plugin-status', '');
      card.setAttribute('data-search', baseName(file.name));
      text(card, 'span', tr('failedBadge'), 'badge failed');
      text(card, 'p', error.message || String(error));
      cards.appendChild(card);
      applyFilters();
      return;
    }
    card.setAttribute('data-plugin-status', result.plugins.map(function (plugin) { return plugin.status; }).join(' '));
    card.setAttribute('data-search', baseName(file.name) + ' ' + result.plugins.map(function (plugin) { return plugin.name; }).join(' '));
    var pluginArea = text(card, 'div', '', 'plugin-list');
    var i;
    var slotInputs = [];
    for (i = 0; i < result.plugins.length; i++) {
      var plugin = result.plugins[i];
      var row = text(pluginArea, 'div', '', 'plugin');
      text(row, 'span', tr('status_' + plugin.status) + ' · ' + plugin.name, 'badge ' + plugin.status);
      if (plugin.note) text(row, 'p', tr(plugin.status));
      if (plugin.slotIssue) text(row, 'p', tr(plugin.slotRemovable ? 'malformedSlot' : 'ambiguousSlot'), 'notice');
      if (plugin.slot !== null && plugin.slot !== undefined) {
        if (plugin.slotRemovable) {
          var choice = text(pluginArea, 'label', '', 'slot-choice');
          var slotInput = document.createElement('input');
          slotInput.type = 'checkbox';
          slotInput.checked = !!(profile && plugin.status === 'missing');
          slotInput.disabled = !safeModeInput.checked;
          slotInput.setAttribute('aria-label', tr('removeSlot') + plugin.slot + ' · ' + plugin.name);
          choice.appendChild(slotInput);
          text(choice, 'span', tr('removeSlot') + plugin.slot + ' · ' + plugin.name);
          slotInputs.push({ input: slotInput, slot: plugin.slot });
          slotInput.addEventListener('change', updateControlState);
        } else {
          text(pluginArea, 'p', tr('removeUnavailable'), 'notice');
        }
      }
    }
    var outputRecord = { name: '', archiveName: '', data: result.output };
    outputs.push(outputRecord);
    var resultArea = text(card, 'div', '', 'conversion-result');
    var applyButton = null;
    var appliedSlots = [];
    if (slotInputs.length) {
      var safeActions = text(card, 'div', '', 'actions');
      text(safeActions, 'p', tr('applyHint'), 'notice');
      applyButton = text(safeActions, 'button', tr('applySelected'));
      applyButton.disabled = true;
      applyButton.addEventListener('click', applySelectedSlots);
    }
    function renderResult(current) {
      resultArea.innerHTML = '';
      card.setAttribute('data-conversion', current.changed ? 'converted' : 'unchanged');
      text(resultArea, 'span', current.changed ? tr('convert') : tr('keep'), 'badge ' + (current.changed ? 'may_reset' : 'ready'));
      text(resultArea, 'span', 'FL ' + current.fromVersion + ' → ' + current.toVersion, 'badge');
      if (current.removedIds.length) text(resultArea, 'span', tr('removed') + current.removedIds.join(', '), 'badge may_reset');
      var changesPanel = text(resultArea, 'details', '', 'event-diff');
      text(changesPanel, 'summary', tr('eventChanges') + ' (' + current.changes.length + ')');
      if (!current.changes.length) text(changesPanel, 'p', tr('noEventChanges'));
      else {
        var changeList = document.createElement('ul');
        current.changes.forEach(function (change) {
          var after = change.after === null ? tr('removedEvent') : change.after;
          text(changeList, 'li', tr('eventLabel') + change.event_index + tr('eventId') + change.event_id + ': ' + change.before + tr('arrow') + after);
        });
        changesPanel.appendChild(changeList);
      }
      current.warnings.forEach(function (warning) { text(resultArea, 'p', warning, 'notice'); });
      var stem = baseName(file.name).replace(/\.fst$/i, '');
      outputRecord.name = current.changed ? stem + '_downgraded.fst' : baseName(file.name);
      outputRecord.archiveName = file.fstArchivePath || file.webkitRelativePath || outputRecord.name;
      outputRecord.data = current.output;
      var actions = text(resultArea, 'div', '', 'actions');
      var button = text(actions, 'button', current.changed ? tr('downloadPreset') : tr('downloadOriginal'));
      button.addEventListener('click', function () { download(outputRecord.name, outputRecord.data); });
      var reportButton = text(actions, 'button', tr('exportReport'), 'secondary');
      reportButton.addEventListener('click', function () {
        var report = FstDowngrade.createReport(bytes, current);
        download('fst-downgrade-report.json', JSON.stringify(report, null, 2), 'application/json');
      });
      applyFilters();
      if (!processing) updateSummaryFromCards();
    }
    function selectedSlots() {
      var selected = [];
      if (safeModeInput.checked) slotInputs.forEach(function (item) { if (item.input.checked) selected.push(item.slot); });
      return selected;
    }
    function updateControlState() {
      slotInputs.forEach(function (item) { item.input.disabled = !safeModeInput.checked; });
      if (applyButton) {
        var selectedKey = selectedSlots().sort().join(',');
        var appliedKey = appliedSlots.slice().sort().join(',');
        applyButton.disabled = !safeModeInput.checked || selectedKey === appliedKey;
      }
    }
    function applySelectedSlots() {
      if (!safeModeInput.checked) return;
      var selected = selectedSlots();
      try {
        renderResult(FstDowngrade.convert(bytes, targetInput.value, profile, selected));
        appliedSlots = selected;
        updateControlState();
      }
      catch (conversionError) { text(resultArea, 'p', conversionError.message || String(conversionError), 'notice'); }
    }
    function refreshSafeMode() {
      updateControlState();
      if (!safeModeInput.checked) {
        try {
          renderResult(FstDowngrade.convert(bytes, targetInput.value, profile, []));
          appliedSlots = [];
          updateControlState();
        }
        catch (conversionError) { text(resultArea, 'p', conversionError.message || String(conversionError), 'notice'); }
      }
    }
    renderResult(result);
    safeModeRefreshers.push(refreshSafeMode);
    cards.appendChild(card);
    applyFilters();
  }
  function processFiles(fileList) {
    var files = [], i, file;
    for (i = 0; i < fileList.length; i++) {
      file = fileList[i];
      if (/\.fst$/i.test(file.name)) files.push(file);
    }
    cards.innerHTML = ''; outputs = []; safeModeRefreshers = []; cardNodes = []; results.hidden = false;
    filterEmpty.hidden = true;
    if (!files.length) {
      summary.textContent = tr('noPresets'); allButton.disabled = true; progressArea.hidden = true; processing = false;
      return;
    }
    progressArea.hidden = false;
    progressBar.max = files.length;
    progressBar.value = 0;
    updateProgress(0, files.length);
    processing = true;
    if (learningProfile) {
      summary.textContent = tr('processing') + files.length + (files.length === 1 ? tr('presetOne') : tr('presetMany'));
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
          leftToLearn--;
          updateProgress(files.length - leftToLearn, files.length);
          if (!leftToLearn) {
            try {
              if (!learnedBytes.length) throw new Error(tr('learnNone'));
              profileDocument = FstDowngrade.learnProfile(learnedBytes, profileVersionInput.value.trim() || null);
              profile = normalizeProfile(profileDocument);
              saveProfileButton.disabled = false;
              exportProfileButton.disabled = false;
              profileStatus.textContent = tr('learned') + profileDocument.preset_count + tr('learnedEnd');
              summary.textContent = tr('learned') + profileDocument.preset_count + tr('presetMany') + (learnFailed ? ' · ' + learnFailed + tr('failed') : '');
            } catch (error) {
              profileStatus.textContent = tr('learnFailed') + (error.message || String(error));
              summary.textContent = tr('learnFailed');
            }
            allButton.disabled = true;
            processing = false;
            learningProfile = false;
            learnButton.setAttribute('aria-pressed', 'false');
            dropTitle.textContent = tr('dropTitle');
          }
        });
      });
      return;
    }
    summary.textContent = tr('processing') + files.length + (files.length === 1 ? tr('presetOne') : tr('presetMany'));
    var pending = files.length;
    for (i = 0; i < files.length; i++) (function (current) {
      readFile(current, function (readError, bytes) {
        if (readError) { showCard(current, null, readError); }
        else {
          try {
            var result = FstDowngrade.convert(bytes, targetInput.value, profile, []);
            showCard(current, result, null, bytes);
          } catch (error) { showCard(current, null, error); }
        }
        pending--;
        updateProgress(files.length - pending, files.length);
        if (!pending) {
          processing = false;
          updateSummaryFromCards();
          allButton.disabled = outputs.length === 0;
        }
      });
    }(files[i]));
  }
  function updateSummaryFromCards() {
    var converted = 0, unchanged = 0, failed = 0;
    cardNodes.forEach(function (card) {
      var status = card.getAttribute('data-conversion');
      if (status === 'converted') converted++;
      else if (status === 'unchanged') unchanged++;
      else if (status === 'failed') failed++;
    });
    summary.textContent = converted + tr('converted') + unchanged + tr('unchanged') + failed + tr('failed');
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
  allButton.addEventListener('click', function () {
    if (outputs.length) download('fst-downgrade.zip', FstDowngrade.zip(outputs), 'application/zip');
  });
}());
