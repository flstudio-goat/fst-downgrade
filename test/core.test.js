const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const vm = require('node:vm');
const FST = require('../src/fst-core.js');
const { newerEq2, wrapperPreset, mixerWithPlugins } = require('./presets.js');

test('FL 25 EQ2 fixture targets FL 20.8.3, drops event 169, and relabels known v8 settings', () => {
  const input = newerEq2();
  const result = FST.convert(input, '20.8.3.1574');
  assert.equal(result.fromVersion, '25.1.6.4997');
  assert.equal(result.toVersion, '20.8.3.1574');
  assert.deepEqual(result.removedIds, [28, 169]);
  assert.deepEqual(result.changes.map((change) => [change.event_index, change.event_id, change.action]), [
    [0, 199, 'changed'], [1, 159, 'changed'], [2, 169, 'removed'], [3, 28, 'removed'], [5, 213, 'changed']
  ]);
  assert.equal(result.changes[0].before, '25.1.6.4997');
  assert.equal(result.changes[0].after, '20.8.3.1574');
  assert.equal(result.settingsFixed, 1);
  const parsed = FST.parse(result.output);
  assert.equal(parsed.events.some((event) => event.id === 169), false);
  assert.deepEqual(parsed.events.filter((event) => [98, 159, 199, 201, 203, 212, 213].includes(event.id)).map((e) => e.id), [199, 159, 201, 213]);
});

test('FL 24+ target keeps event 169 and does not relabel EQ2', () => {
  const result = FST.convert(newerEq2(), '24.1.1.1');
  assert.deepEqual(result.removedIds, [28]);
  assert.equal(result.settingsFixed, 0);
  assert.ok(FST.parse(result.output).events.some((event) => event.id === 169));
});

test('Fruity Wrapper 11 and 12 are relabelled only for fully known chunks', () => {
  const known = FST.convert(wrapperPreset(12, [1, 2]), '20.8.3.1574');
  assert.equal(known.wrappersFixed, 1);
  const state = FST.parse(known.output).events.find((event) => event.id === 213);
  assert.equal(known.output[state.dataStart], 10);
  const unknown = FST.convert(wrapperPreset(11, [1, 99]), '20.8.3.1574');
  assert.equal(unknown.wrappersFixed, 0);
  assert.match(unknown.warnings.join(' '), /unknown or malformed chunks/);
});

test('profiles report unfamiliar plugins and may supply learned wrapper chunk IDs', () => {
  const profile = {
    known_event_ids: { 159: true, 199: true, 201: true, 203: true, 213: true },
    wrapper_chunk_ids: [99],
    plugins: { 'Fruity Wrapper': { name: 'Fruity Wrapper', settings_version: 12 } }
  };
  const result = FST.convert(wrapperPreset(12, [99]), '20.8.3.1574', profile);
  assert.equal(result.wrappersFixed, 1);
  assert.equal(result.plugins[0].status, 'ready');
  const noWrapper = FST.convert(wrapperPreset(12, [99]), '20.8.3.1574', {
    known_event_ids: { 159: true, 199: true, 201: true, 203: true, 213: true },
    wrapper_chunk_ids: [], plugins: {}
  });
  assert.equal(noWrapper.plugins[0].status, 'missing');
  assert.equal(noWrapper.wrappersFixed, 0);
});

test('plugin report uses ready, may_reset, missing, and unknown states with explanations', () => {
  const readyProfile = {
    known_event_ids: { 159: true, 199: true, 201: true, 203: true, 213: true },
    wrapper_chunk_ids: [1, 2],
    plugins: { 'Fruity Wrapper': { name: 'Fruity Wrapper', settings_version: 12 } }
  };
  const ready = FST.convert(wrapperPreset(12, [1]), '20.8.3.1574', readyProfile).plugins[0];
  assert.equal(ready.status, 'ready');
  assert.match(ready.note, /not guaranteed/);

  const newerProfile = JSON.parse(JSON.stringify(readyProfile));
  newerProfile.plugins['Fruity Wrapper'].settings_version = 10;
  const mayReset = FST.convert(wrapperPreset(12, [1]), '20.8.3.1574', newerProfile).plugins[0];
  assert.equal(mayReset.status, 'may_reset');
  assert.match(mayReset.note, /may reset or fail/);

  const missing = FST.convert(wrapperPreset(12, [1]), '20.8.3.1574', {
    known_event_ids: {}, wrapper_chunk_ids: [], plugins: {}
  }).plugins[0];
  assert.equal(missing.status, 'missing');
  assert.match(missing.note, /not observed/);

  const unknown = FST.convert(wrapperPreset(12, [1]), '20.8.3.1574').plugins[0];
  assert.equal(unknown.status, 'unknown');
  assert.match(unknown.note, /unknown/);
});

test('web profile learning emits the CLI JSON schema', () => {
  const learned = FST.learnProfile([newerEq2()], '25.1.6.4997');
  assert.deepEqual(learned.known_event_ids, [28, 159, 169, 199, 201, 213]);
  assert.equal(learned.fl_version, '25.1.6.4997');
  assert.deepEqual(learned.plugins, [{
    internal: 'Fruity Parametric EQ 2',
    name: 'Fruity Parametric EQ 2',
    settings_version: 8,
    presets: 1
  }]);
});

test('download-all ZIP preserves preset folder paths and bytes', () => {
  const first = Buffer.from(newerEq2());
  const second = Buffer.from([1, 2, 3, 4]);
  const zip = Buffer.from(FST.zip([
    { name: 'chain_downgraded.fst', archiveName: 'FL Presets/Vocals/chain_downgraded.fst', data: first },
    { name: 'Bass.fst', archiveName: 'FL Presets/Bass/Bass.fst', data: second }
  ]));
  const entries = readStoredZip(zip);
  assert.deepEqual(entries.map((entry) => entry.name), [
    'FL Presets/Vocals/chain_downgraded.fst',
    'FL Presets/Bass/Bass.fst'
  ]);
  assert.deepEqual(entries.map((entry) => entry.data), [first, second]);
  assert.throws(() => FST.zip([{ name: '../outside.fst', data: first }]), /Invalid ZIP entry path/);
});

test('a learned profile never removes protected events', () => {
  const profile = { known_event_ids: { 159: true, 199: true }, wrapper_chunk_ids: [], plugins: {} };
  const result = FST.convert(newerEq2(), '20.8.3.1574', profile);
  const ids = FST.parse(result.output).events.map((event) => event.id);
  for (const id of [159, 199, 201, 213]) assert.ok(ids.includes(id), 'event ' + id + ' was removed');
});

test('safe mode removes only selected mixer blocks and preserves their slot markers', () => {
  const input = mixerWithPlugins(['Alpha', 'Beta', 'Gamma']);
  const profile = {
    known_event_ids: Object.fromEntries([31, 30, 98, 199, 159, 201, 203, 212, 213, 155, 128, 41].map((id) => [id, true])),
    wrapper_chunk_ids: [], plugins: {}
  };
  const unchanged = FST.convert(input, '20.8.3.1574', profile);
  assert.equal(FST.parse(unchanged.output).events.filter((event) => event.id === 201).length, 3);

  for (const slot of [1, 2, 3]) {
    const result = FST.convert(input, '20.8.3.1574', profile, [slot]);
    const events = FST.parse(result.output).events;
    assert.equal(events.filter((event) => event.id === 201).length, 2);
    assert.deepEqual(events.filter((event) => event.id === 98).map((event) => event.value), [0, 1, 2]);
    assert.ok(events.some((event) => event.id === 31));
    assert.ok(events.some((event) => event.id === 30));
    assert.ok(!result.removedIds.includes(98));
    for (const eventId of [201, 203, 212, 213, 155, 128, 41]) {
      assert.ok(result.changes.some((change) => change.event_id === eventId && change.action === 'removed'));
    }
    assert.equal(events.filter((event) => event.id === 212).length, 2);
  }
});

test('safe mode requires explicit malformed-slot selection and refuses ambiguous boundaries', () => {
  const profile = {
    known_event_ids: Object.fromEntries([31, 30, 98, 199, 159, 201, 203, 212, 213, 155, 128, 41].map((id) => [id, true])),
    wrapper_chunk_ids: [], plugins: {}
  };
  const malformed = mixerWithPlugins(['Alpha', 'Beta'], { malformedSlot: 1 });
  const kept = FST.convert(malformed, '20.8.3.1574', profile);
  assert.equal(FST.parse(kept.output).events.filter((event) => event.id === 201).length, 2);
  const removed = FST.convert(malformed, '20.8.3.1574', profile, [1]);
  assert.ok(removed.warnings.some((warning) => /appears malformed/.test(warning)));

  const ambiguous = FST.convert(mixerWithPlugins(['Alpha', 'Beta'], { omitMarker: 1 }), '20.8.3.1574', profile, [2]);
  assert.ok(ambiguous.warnings.some((warning) => /boundaries are ambiguous/.test(warning)));
  assert.equal(FST.parse(ambiguous.output).events.filter((event) => event.id === 201).length, 2);
});

test('bug reports contain compatibility metadata without paths or preset state', () => {
  const input = mixerWithPlugins(['C:\\Users\\sample\\Plugins\\Private Synth']);
  const result = FST.convert(input, '20.8.3.1574');
  const report = FST.createReport(input, result);
  assert.equal(report.source_version, '25.1.6.4997');
  assert.equal(report.target_version, '20.8.3.1574');
  assert.deepEqual(report.event_ids, FST.parse(input).events.map((event) => event.id));
  assert.equal(report.plugins[0].name, '[name omitted]');
  assert.ok(report.changes.every((change) => Object.keys(change).sort().join(',') === 'action,event_id,event_index'));
  const serialized = JSON.stringify(report);
  assert.doesNotMatch(serialized, /C:\\\\Users|audio|path|before|after|output|filename|preset_bytes/i);
});

test('CLI slot selection matches JavaScript for first, middle, and last slots', (t) => {
  const cli = cliPath();
  if (!fs.existsSync(cli)) return t.skip('Build the Rust CLI before running cross-implementation parity tests.');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fst-safe-parity-'));
  try {
    const source = path.join(dir, 'mixer.fst');
    const input = mixerWithPlugins(['Alpha', 'Beta', 'Gamma']);
    fs.writeFileSync(source, input);
    for (const slot of [1, 2, 3]) {
      const output = path.join(dir, 'out-' + slot);
      const run = spawnSync(cli, [source, '--fl', '20.8.3.1574', '--drop-slot', String(slot), '--out', output], { encoding: 'utf8' });
      assert.equal(run.status, 0, run.stderr || run.stdout);
      const actual = fs.readFileSync(path.join(output, 'mixer.fst'));
      const expected = Buffer.from(FST.convert(input, '20.8.3.1574', null, [slot]).output);
      assert.deepEqual(actual, expected);
      assert.deepEqual(fs.readFileSync(source), Buffer.from(input));
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('Rust CLI and JavaScript core produce byte-identical fixture outputs', (t) => {
  const cli = cliPath();
  if (!fs.existsSync(cli)) return t.skip('Build the Rust CLI before running cross-implementation parity tests.');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fst-parity-'));
  try {
    const source = path.join(dir, 'source.fst');
    const output = path.join(dir, 'out');
    fs.writeFileSync(source, newerEq2());
    const run = spawnSync(cli, [source, '--fl', '20.8.3.1574', '--out', output], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr || run.stdout);
    const actual = fs.readFileSync(path.join(output, 'source.fst'));
    const expected = Buffer.from(FST.convert(newerEq2(), '20.8.3.1574').output);
    assert.deepEqual(actual, expected);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI learns a profile by scanning an FL preset folder', (t) => {
  const cli = cliPath();
  if (!fs.existsSync(cli)) return t.skip('Build the Rust CLI before running profile integration tests.');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fst-learn-'));
  try {
    const install = path.join(dir, 'FL Studio');
    const presets = path.join(install, 'Presets');
    fs.mkdirSync(presets, { recursive: true });
    fs.writeFileSync(path.join(presets, 'eq.fst'), newerEq2());
    const profilePath = path.join(dir, 'learned.json');
    const learn = spawnSync(cli, ['--learn', install, '--profile-out', profilePath], { encoding: 'utf8' });
    assert.equal(learn.status, 0, learn.stderr || learn.stdout);
    const profile = JSON.parse(fs.readFileSync(profilePath, 'utf8'));
    assert.equal(profile.preset_count, 1);
    assert.ok(profile.known_event_ids.includes(169));
    assert.equal(profile.plugins[0].internal, 'Fruity Parametric EQ 2');
    assert.equal(profile.plugins[0].settings_version, 8);
    assert.deepEqual(profile, FST.learnProfile([newerEq2()], null));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('CLI recursively converts folders without changing sources and supports dry-run', (t) => {
  const cli = cliPath();
  if (!fs.existsSync(cli)) return t.skip('Build the Rust CLI before running CLI integration tests.');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fst-folder-'));
  try {
    const sourceDir = path.join(dir, 'presets');
    const nested = path.join(sourceDir, 'nested');
    const source = path.join(nested, 'chain.fst');
    const out = path.join(dir, 'out');
    fs.mkdirSync(nested, { recursive: true });
    const original = Buffer.from(newerEq2());
    fs.writeFileSync(source, original);
    let run = spawnSync(cli, [sourceDir, '--fl', '20.8.3.1574', '--out', out], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr || run.stdout);
    const converted = fs.readFileSync(path.join(out, 'presets', 'nested', 'chain.fst'));
    assert.deepEqual(converted, Buffer.from(FST.convert(newerEq2(), '20.8.3.1574').output));
    assert.deepEqual(fs.readFileSync(source), original);

    run = spawnSync(cli, [sourceDir, '--fl', '20.8.3.1574', '--out', out], { encoding: 'utf8' });
    assert.equal(run.status, 1);
    assert.deepEqual(fs.readFileSync(path.join(out, 'presets', 'nested', 'chain.fst')), converted);

    const dryRunOut = path.join(dir, 'dry');
    run = spawnSync(cli, [sourceDir, '--fl', '20.8.3.1574', '--out', dryRunOut, '--dry-run'], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr || run.stdout);
    assert.equal(fs.existsSync(dryRunOut), false);

    run = spawnSync(cli, [source, '--inspect', '--out', path.join(dir, 'inspect')], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr || run.stdout);
    assert.match(run.stdout, /1 preset\(s\) inspected/);
    assert.equal(fs.existsSync(path.join(dir, 'inspect')), false);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('standalone index.html embeds the matching converter with no external scripts', () => {
  const html = fs.readFileSync('index.html', 'utf8');
  const scripts = Array.from(html.matchAll(/<script>\s*([\s\S]*?)<\/script>/g));
  assert.equal(scripts.length, 2);
  assert.doesNotMatch(html, /<script[^>]+src=/i);
  assert.match(html, /language-toggle/);
  assert.match(html, /Export report \(no paths or preset data\)/);
  assert.match(html, /id="progress"/);
  assert.match(html, /id="conversion-filter"/);
  assert.match(html, /id="plugin-filter"/);
  assert.match(html, /aria-keyshortcuts="Enter Space"/);
  assert.match(html, /Wtyczka i format ustawień zaobserwowano jako zgodne/);
  const window = {};
  vm.runInNewContext(scripts[0][1], { window });
  const webResult = window.FstDowngrade.convert(newerEq2(), '20.8.3.1574');
  const coreResult = FST.convert(newerEq2(), '20.8.3.1574');
  assert.deepEqual(Buffer.from(webResult.output), Buffer.from(coreResult.output));
});

test('offline core rejects malformed input', () => {
  assert.throws(() => FST.convert(new Uint8Array([1, 2, 3]), '20.8.3.1574'), /not an FL Studio preset/);
});

test('parser and converter handle every truncation and deterministic random preset without crashes', () => {
  const valid = newerEq2();
  function invokeSafely(input) {
    for (const operation of [() => FST.parse(input), () => FST.convert(input, '20.8.3.1574')]) {
      try { operation(); }
      catch (error) { assert.equal(error.name, 'Error', error.message); }
    }
  }
  for (let end = 0; end < valid.length; end++) {
    assert.doesNotThrow(() => invokeSafely(valid.subarray(0, end)));
  }

  let state = 0xA341316C;
  for (let test = 0; test < 512; test++) {
    state = (state ^ (state << 13)) >>> 0;
    state = (state ^ (state >>> 17)) >>> 0;
    state = (state ^ (state << 5)) >>> 0;
    const length = state % 192;
    const input = new Uint8Array(22 + length);
    input.set([70, 76, 104, 100, 6, 0, 0, 0, 64, 0, 1, 0, 96, 0, 70, 76, 100, 116], 0);
    input[18] = length & 255;
    input[19] = length >>> 8 & 255;
    input[20] = length >>> 16 & 255;
    input[21] = length >>> 24 & 255;
    for (let i = 0; i < length; i++) {
      state = (state ^ (state << 13)) >>> 0;
      state = (state ^ (state >>> 17)) >>> 0;
      state = (state ^ (state << 5)) >>> 0;
      input[22 + i] = state & 255;
    }
    assert.doesNotThrow(() => invokeSafely(input));
  }
});

function cliPath() {
  const cliName = process.platform === 'win32' ? 'fst-downgrade.exe' : 'fst-downgrade';
  return path.resolve('target', 'debug', cliName);
}

function readStoredZip(bytes) {
  const eocd = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  assert.notEqual(eocd, -1);
  const count = bytes.readUInt16LE(eocd + 10);
  let offset = bytes.readUInt32LE(eocd + 16);
  const entries = [];
  for (let i = 0; i < count; i++) {
    assert.equal(bytes.readUInt32LE(offset), 0x02014b50);
    const size = bytes.readUInt32LE(offset + 20);
    const nameLength = bytes.readUInt16LE(offset + 28);
    const extraLength = bytes.readUInt16LE(offset + 30);
    const commentLength = bytes.readUInt16LE(offset + 32);
    const localOffset = bytes.readUInt32LE(offset + 42);
    const name = bytes.subarray(offset + 46, offset + 46 + nameLength).toString('utf8');
    const localNameLength = bytes.readUInt16LE(localOffset + 26);
    const localExtraLength = bytes.readUInt16LE(localOffset + 28);
    const dataStart = localOffset + 30 + localNameLength + localExtraLength;
    entries.push({ name, data: bytes.subarray(dataStart, dataStart + size) });
    offset += 46 + nameLength + extraLength + commentLength;
  }
  return entries;
}
