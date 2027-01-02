function varint(value, out) {
  do {
    var byte = value & 127;
    value = Math.floor(value / 128);
    out.push(byte | (value ? 128 : 0));
  } while (value);
}

function varEvent(id, data, body) {
  body.push(id);
  varint(data.length, body);
  for (var i = 0; i < data.length; i++) body.push(data[i]);
}

function utf16(value) {
  var out = [];
  for (var i = 0; i < value.length; i++) {
    var code = value.charCodeAt(i);
    out.push(code & 255, code >>> 8);
  }
  out.push(0, 0);
  return out;
}

function newerEq2() {
  var body = [];
  var version = [];
  for (var i = 0; i < '25.1.6.4997'.length; i++) version.push('25.1.6.4997'.charCodeAt(i));
  version.push(0);
  varEvent(199, version, body);
  body.push(159, 4997 & 255, 4997 >>> 8, 0, 0);
  body.push(169, 1, 0, 0, 0);
  body.push(28, 1);
  varEvent(201, utf16('Fruity Parametric EQ 2'), body);
  var state = new Array(354).fill(0);
  state[0] = 8;
  varEvent(213, state, body);
  var out = [70, 76, 104, 100, 6, 0, 0, 0, 48, 0, 1, 0, 96, 0, 70, 76, 100, 116];
  var n = body.length;
  out.push(n & 255, n >>> 8 & 255, n >>> 16 & 255, n >>> 24 & 255);
  return new Uint8Array(out.concat(body));
}

function wrapper(version, chunkIds) {
  var state = [version & 255, version >>> 8 & 255, version >>> 16 & 255, version >>> 24 & 255];
  for (var i = 0; i < chunkIds.length; i++) {
    var id = chunkIds[i];
    state.push(id & 255, id >>> 8 & 255, id >>> 16 & 255, id >>> 24 & 255);
    state.push(4, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0);
  }
  return state;
}

function wrapperPreset(version, chunks) {
  var body = [];
  var versionText = [];
  var text = '25.1.6.4997';
  for (var i = 0; i < text.length; i++) versionText.push(text.charCodeAt(i));
  versionText.push(0);
  varEvent(199, versionText, body);
  body.push(159, 133, 19, 0, 0);
  body.push(169, 1, 0, 0, 0);
  varEvent(201, utf16('Fruity Wrapper'), body);
  varEvent(203, utf16('Example VST'), body);
  varEvent(213, wrapper(version, chunks), body);
  var out = [70, 76, 104, 100, 6, 0, 0, 0, 48, 0, 1, 0, 96, 0, 70, 76, 100, 116];
  out.push(body.length & 255, body.length >>> 8 & 255, body.length >>> 16 & 255, body.length >>> 24 & 255);
  return new Uint8Array(out.concat(body));
}

function mixerWithPlugins(names, options) {
  options = options || {};
  var body = [];
  var text = '25.1.6.4997';
  var version = [];
  for (var i = 0; i < text.length; i++) version.push(text.charCodeAt(i));
  version.push(0);
  varEvent(199, version, body);
  body.push(159, 133, 19, 0, 0);
  body.push(31, 7);
  names.forEach(function (name, index) {
    varEvent(201, utf16(name), body);
    varEvent(203, utf16(name + ' display'), body);
    body.push(155, 1, 0, 0, 0);
    body.push(128, 2, 0, 0, 0);
    body.push(41, 3);
    varEvent(212, [index, 0, 0, 0], body);
    varEvent(213, index + 1 === options.malformedSlot ? [1, 0] : [1, 0, 0, 0, 9], body);
    if (index + 1 !== options.omitMarker) body.push(98, index & 255, index >>> 8 & 255);
  });
  body.push(30, 8);
  var out = [70, 76, 104, 100, 6, 0, 0, 0, 64, 0, 1, 0, 96, 0, 70, 76, 100, 116];
  out.push(body.length & 255, body.length >>> 8 & 255, body.length >>> 16 & 255, body.length >>> 24 & 255);
  return new Uint8Array(out.concat(body));
}

module.exports = { newerEq2: newerEq2, wrapperPreset: wrapperPreset, mixerWithPlugins: mixerWithPlugins };
