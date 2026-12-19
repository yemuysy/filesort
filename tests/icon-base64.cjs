'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = fs.readFileSync('ui/box.js', 'utf8');
const start = source.indexOf('  function bytesToBase64');
const end = source.indexOf('  function setIcon', start);
assert.ok(start >= 0 && end > start, 'bytesToBase64 is missing');
const ctx = { btoa: (value) => Buffer.from(value, 'binary').toString('base64') };
vm.runInNewContext(source.slice(start, end) + '\nresult = bytesToBase64;', ctx);
for (const size of [0, 1, 3, 8191, 8192, 8193, 20000]) {
  const bytes = Uint8Array.from({ length: size }, (_, i) => (i * 37 + 11) & 255);
  assert.equal(ctx.result(bytes), Buffer.from(bytes).toString('base64'), String(size));
}
console.log('Icon base64 conversion OK');
