'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('ui/memory.js', 'utf8');
const pending = [];
const handlers = {};
const timers = [];
let focused = true;
const body = { classList: { contains: () => false } };
const ctx = vm.createContext({
  window: { addEventListener: (name, fn) => { handlers[name] = fn; }, __TAURI__: { core: { invoke: (cmd, data) => new Promise((resolve, reject) => pending.push({ cmd, data, resolve, reject })) } } },
  navigator: { userAgent: 'Windows' },
  document: { hidden: false, hasFocus: () => focused, body, getElementById: () => null, addEventListener: () => {} },
  addEventListener: (name, fn) => { handlers[name] = fn; },
  clearTimeout: () => {},
  setTimeout: (fn) => { timers.push(fn); return timers.length; },
});
vm.runInContext(source, ctx);
assert.equal(pending.length, 0);
(async () => {
  focused = false;
  handlers.blur();
  assert.equal(timers.length, 1);
  timers.shift()();
  assert.equal(pending.length, 1);
  const first = pending.shift();
  focused = true;
  handlers.focus();
  assert.equal(pending.length, 1);
  first.reject(new Error('stale'));
  await Promise.resolve();
  focused = false;
  handlers.blur();
  timers.shift()();
  assert.equal(pending.length, 2);
  pending[0].resolve();
  pending[1].resolve();
  console.log('Memory target race guard passed');
})().catch((error) => { console.error(error); process.exitCode = 1; });
