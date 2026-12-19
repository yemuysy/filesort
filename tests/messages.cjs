const { readFileSync } = require('node:fs');
const { runInNewContext } = require('node:vm');
const assert = require('node:assert/strict');
const src = (f) => readFileSync('ui/' + f, 'utf8');
const messages = runInNewContext(src('messages.js') + '\nmessages');
for (const [id, pair] of Object.entries(messages)) {
  assert.equal(pair.length, 2, id);
  assert.ok(
    pair.every((s) => s.trim()),
    id,
  );
  const slots = (s) => (s.match(/\{[a-z]+\}/gi) || []).sort();
  assert.deepEqual(slots(pair[0]), slots(pair[1]), id);
}
for (const m of (
  src('index.html') + src('settings.html') + src('settings.js') +
  src('app.js') +
  src('desk.js') +
  src('box.js') +
  src('box-hub.js')
).matchAll(/(?:data-t="|[^\w]t\(['\"])(\w+)/g)) {
  assert.ok(messages[m[1]], m[1]);
}
console.log(Object.keys(messages).length, 'EN + zh-CN');

for (const [, id] of src('desk.js').matchAll(/\$\('([a-zA-Z]+)'\)/g))
  assert.ok(src('index.html').includes('id="' + id + '"'), id);

for (const [, id] of src('box.js').matchAll(/\$\('([a-zA-Z]+)'\)/g)) {
  assert.ok(src('box.html').includes('id="' + id + '"') || id === 'tint', id);
}
