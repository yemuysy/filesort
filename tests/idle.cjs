'use strict';
// Deterministic clock for the real preview scheduler. No application data or IPC.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const src = fs.readFileSync('ui/app.js', 'utf8');
const start = src.indexOf('let nextPreview');
const end = src.indexOf('function scan(', start);
assert(start >= 0 && end > start);
const controls = { schedule: { value: 'off' }, search: { value: '' }, pauseAuto: {} };
const pending = new Map();
let id = 0, now = 0, scans = 0, dialog = false, closed;
const ctx = vm.createContext({
  Date: { now: () => now },
  plan: {}, view: 'organize', tab: 'all', group: '', busy: false, chosen: new Set(),
  $: id => controls[id],
  document: {
    querySelector: () => dialog,
    addEventListener: (name, f) => { if (name === 'close') closed = f; },
  },
  scan: auto => { assert.equal(auto, true); scans++; },
  draw: () => ctx.armPreview(),
  clearTimeout: key => pending.delete(key),
  setTimeout: (f, ms) => {
    assert(ms >= 0);
    pending.set(++id, { f, due: now + ms });
    assert.equal(pending.size, 1);
    return id;
  },
});
vm.runInContext(src.slice(start, end), ctx);
async function fire() {
  assert.equal(pending.size, 1);
  const [key, task] = pending.entries().next().value;
  pending.delete(key);
  await task.f();
}
function mode(value) {
  controls.schedule.value = value;
  controls.schedule.onchange();
}
function due() {
  return pending.values().next().value?.due;
}
(async () => {
  ctx.armPreview();
  assert.equal(pending.size, 0);
  mode('timer');
  assert.equal(due(), 300000);
  mode('watch');
  for (let i = 0; i < 100; i++) ctx.armPreview();
  assert.equal(due(), 60000);
  now = 50000;
  await fire();
  assert.equal(scans, 0);
  assert.equal(due(), 60000);
  for (const [key, value] of [['busy', true], ['group', 'notes'], ['tab', 'ready'], ['view', 'desktop'], ['plan', null]]) {
    const old = ctx[key];
    ctx[key] = value;
    ctx.armPreview();
    assert.equal(pending.size, 0);
    ctx[key] = old;
    ctx.armPreview();
    assert.equal(due(), 60000);
  }
  ctx.chosen.add(5);
  ctx.armPreview();
  assert.equal(pending.size, 0);
  ctx.chosen.clear();
  ctx.armPreview();
  dialog = true;
  now = 61000;
  await fire();
  assert.equal(scans, 0);
  assert.equal(pending.size, 0);
  dialog = false;
  closed();
  assert.equal(due(), now);
  await fire();
  assert.equal(scans, 1);
  mode('timer');
  controls.pauseAuto.onclick();
  closed();
  assert.equal(pending.size, 0);
  assert.equal(controls.schedule.value, 'off');
  console.log('Preview deadlines and pause passed / 预览定时与暂停测试通过');
})().catch(e => { console.error(e); process.exitCode = 1; });
