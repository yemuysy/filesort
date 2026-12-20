// 仅用合成目录数据 / Synthetic item states only. No shell or Tauri IPC.
const assert = require('node:assert/strict');
const vm = require('node:vm'),
  fs = require('node:fs');
class El {
  constructor(tag) {
    this.tag = tag;
    this.value = '';
    this.hidden = false;
    this.dataset = {};
    this.style = { setProperty() {} };
    this.classList = { add() {}, remove() {}, toggle() {} };
    this.children = [];
    this.textContent = '';
    this.className = '';
    this.listeners = new Map();
  }
  setAttribute(k, v) {
    this[k] = v;
  }
  removeAttribute(k) {
    delete this[k];
  }
  addEventListener(type, listener) {
    const list = this.listeners.get(type) ?? [];
    list.push(listener);
    this.listeners.set(type, list);
  }
  dispatch(type, event = {}) {
    for (const listener of this.listeners.get(type) ?? []) listener(event);
  }
  contains(node) {
    return node === this || this.children.some((child) => child?.contains?.(node));
  }
  focus() {}
  close() {
    this.open = false;
  }
  showModal() {
    this.open = true;
  }
  append(...nodes) {
    for (const n of nodes) {
      if (typeof n == 'string') continue;
      this.children.push(n);
      n.parent = this;
    }
  }
  replaceWith(node) {
    const c = this.parent.children;
    c[c.indexOf(this)] = node;
    node.parent = this.parent;
  }
  replaceChildren(...nodes) {
    this.children = [];
    this.append(...nodes);
  }
  remove() {
    if (this.parent) this.parent.children.splice(this.parent.children.indexOf(this), 1);
    this.parent = null;
  }
  insertBefore(n, b) {
    n.remove();
    this.children.splice(b ? this.children.indexOf(b) : this.children.length, 0, n);
    n.parent = this;
  }
  get nextElementSibling() {
    const c = this.parent?.children;
    return c?.[c.indexOf(this) + 1] ?? null;
  }
  get firstElementChild() {
    return this.children[0];
  }
  get lastElementChild() {
    return this.children.at(-1);
  }
  get childElementCount() {
    return this.children.length;
  }
  *desc() {
    for (const n of this.children) {
      yield n;
      yield* n.desc();
    }
  }
  querySelector(q) {
    const m = /^\[data-id="(.+)"\]$/.exec(q);
    return [...this.desc()].find((n) =>
      m ? n.dataset.id === m[1] : q.startsWith('.') ? n.className === q.slice(1) : n.tag === q,
    );
  }
}
const tick = () => new Promise((r) => setImmediate(r));
const ids = ['a'.repeat(64), 'b'.repeat(64)],
  key = 'custom11';
const base = ['apps', 'folders', 'documents', 'media', 'webLinks', 'otherFiles'].map((key) => ({
  key,
  name: '',
  ids: [],
  folded: false,
}));
const groups = [{ key, name: 'Fixture', ids, folded: false }, ...base];
async function scenario(locale) {
  let fail = false;
  let stamp = '0',
    state = 'unchecked',
    stall = false,
    release;
  const log = [],
    channels = [],
    saved = new Map([
      ['locale', locale],
      ['filesort.desktop.v1', JSON.stringify({ version: 1, groups })],
    ]);
  function ctrl(win, boxKey = key) {
    const elements = {};
    const get = (id) => (elements[id] ??= new El(id));
    for (const id of ['refresh', 'deskFoot', 'boxMenu', 'newGroup']) get(id).append(new El('span'));
    get('deskScope').value = 'all';
    get('schedule').value = 'off';
    class Bus {
      constructor() {
        channels.push(this);
      }
      postMessage(data) {
        for (const peer of channels)
          if (peer !== this) peer.onmessage?.({ data: structuredClone(data) });
      }
    }
    const ipc = async (cmd, args = {}) => {
      log.push({ win, cmd, ...args });
      switch (cmd) {
        case 'release_info':
          return { windows: true };
        case 'box_action':
          return args.action === 'id' ? boxKey : null;
        case 'box_mode':
          return 'normal';
        case 'tray_language':
          return false;
        case 'box_collect':
          return;
        case 'desktop_list':
          if (fail) throw 'deskUnavailable';
          return {
            skipped: 0,
            items: ids.map((id, i) => ({
              name: i ? 'Sample App.lnk' : '此电脑.lnk',
              id,
              kind: 'apps',
              stamp,
              state,
              public: false,
              external: false,
            })),
          };
        case 'desktop_open':
          if (args.stamp !== stamp) throw 'deskChanged';
          return;
        case 'desktop_context':
          if (args.stamp !== stamp) throw 'deskChanged';
          return;
        case 'box_icons': {
          if (args.stamps.length !== args.ids.length || args.stamps.some((s) => s !== stamp))
            throw Error('Wrong icon target version');
          const results = args.ids.map((id) => [id, [Number(stamp)]]);
          if (stall) await new Promise((r) => (release = r));
          return results;
        }
        default:
          throw Error(cmd);
      }
    };
    const document = new El('#document');
    Object.assign(document, {
      getElementById: get,
      documentElement: new El('html'),
      body: new El('body'),
      createElement: (t) => new El(t),
      createElementNS: (_, t) => new El(t),
      createDocumentFragment: () => new El('#'),
      querySelector: (q) => (q === 'header' ? get('header') : null),
      querySelectorAll: () => [],
    });
    const globals = {
      document,
      console,
      navigator: { language: locale, userAgent: 'Windows NT 10.0' },
      BroadcastChannel: Bus,
      btoa,
      localStorage: { getItem: (k) => saved.get(k) ?? null, setItem: (k, v) => saved.set(k, v) },
      setTimeout() {
        return 1;
      },
      clearTimeout() {},
      setInterval() {
        return 1;
      },
      clearInterval() {},
      addEventListener() {},
      __TAURI__: { core: { invoke: ipc } },
    };
    globals.window = globals;
    const ctx = vm.createContext(globals);
    const run = (src) => vm.runInContext(src, ctx);
    const load = (file) => {
      const src = fs.readFileSync('ui/' + file + '.js', 'utf8');
      return run(src);
    };
    load('messages');
    load('keys');
    return { get, run, load, document };
  }
  const main = ctrl('main');
  main.load('app');
  main.load('desk');
  main.load('box-hub');
  await tick();
  await main.get('desktop').onclick();
  await main.run("boxHub.show('custom11')");
  const box = ctrl('box');
  await box.load('box');
  await tick();
  const item = (i) => box.get('grid').children[i];
  const mainItem = (i) =>
    main
      .get('deskScroll')
      .querySelector('[data-id="' + ids[i] + '"]')
      .querySelector('.deskLaunch');
  const title = (s) => main.run('messages.' + s + '[lang]');
  const launches = () => log.filter((x) => x.cmd === 'desktop_open');
  const icons = () => log.filter((x) => x.cmd === 'box_icons');
  assert.equal(item(0).className, 'unchecked');
  assert.equal(icons().length, 0);
  for (const i of [0, 1]) {
    assert(mainItem(i).title.includes(title('unchecked')));
    assert(item(i).title.includes(title('unchecked')));
    item(i).ondblclick();
    assert.equal(launches().length, i);
    await mainItem(i).onclick();
    assert.equal(launches().length, i + 1);
  }
  stamp = '1';
  state = 'available';
  // Reveal the existing main desktop tab while its in-memory state is stale.
  const reads = () => log.filter((x) => x.cmd === 'desktop_list').length;
  const oldReads = reads();
  box.get('menu').onclick();
  box.get('options').children[6].onclick();
  await tick();
  assert.equal(
    reads(),
    oldReads + 1,
    'Opening FileSort from the box must recheck Shell registration',
  );
  assert.equal(item(0).className, 'available');
  assert.equal(box.get('toast').hidden, true, 'A resolved warning must dismiss');
  const contexts = () => log.filter((x) => x.cmd === 'desktop_context');
  item(0).onpointerdown({ button: 2, preventDefault() {}, stopPropagation() {} });
  assert.equal(box.get('panel').open, true, 'Windows box right-button must open item menu');
  assert.equal(box.get('options').children[0].textContent, title('deskOpen'), 'Item menu must open directly');
  const menuSize = box.get('options').children.length;
  await item(0).oncontextmenu({ preventDefault() {}, stopPropagation() {} });
  assert.equal(box.get('panel').open, true, 'contextmenu must keep item menu open');
  assert.equal(box.get('options').children.length, menuSize, 'Right-click must not duplicate the dialog');
  box.document.dispatch('pointerdown', { target: box.get('grid') });
  assert.equal(box.get('panel').open, false, 'Clicking box content must close the item menu');
  item(0).onpointerdown({ button: 2, preventDefault() {}, stopPropagation() {} });
  assert.equal(box.get('panel').open, true, 'Item menu must reopen after outside dismissal');
  const other = ctrl('other', 'other22');
  await other.load('box');
  await tick();
  other.document.dispatch('pointerdown', { target: other.get('grid') });
  assert.equal(box.get('panel').open, false, 'Clicking another box must close the current menu');
  box.get('panel').close();
  assert.equal(contexts().length, 0, 'Item menu must not depend on a blocked native popup');
  const stay = item(0);
  await main.get('refresh').onclick();
  await tick();
  assert.equal(item(0), stay, 'Unchanged rows must keep focus and pointer capture');
  assert.equal(launches().length, 2, 'Refreshing must not execute links');
  fail = true;
  await main.get('refresh').onclick();
  await tick();
  assert.equal(main.get('notice').hidden, false, 'Refresh failure must remain visible');
  assert.equal(item(0), stay, 'A temporary read error must not empty the box');
  assert.equal(log.filter((x) => x.cmd === 'box_collect').at(-1).ids.length, 2);
  fail = false;
  await main.run('window.refreshFileSortDesktop()');
  await tick();
  assert.equal(main.get('notice').hidden, true);
  assert.equal(item(0), stay);
  const beforeBusy = reads();
  main.run('busy=true');
  await main.run('window.refreshFileSortDesktop()');
  main.run('busy=false');
  assert.equal(reads(), beforeBusy);
  for (const i of [0, 1]) {
    assert(!mainItem(i).title.includes(title('unchecked')));
    assert(!item(i).title.includes(title('unchecked')));
    assert.equal(mainItem(i).firstElementChild.textContent, i ? 'S' : '此');
    assert.equal(item(i).firstElementChild.tag, 'img');
    assert.equal(item(i).className, 'available');
    await mainItem(i).onclick();
    item(i).ondblclick();
    item(i).onkeydown({ key: 'Enter', preventDefault() {} });
  }
  await tick();
  assert.equal(launches().length, 8);
  for (const x of launches().slice(2)) {
    assert.equal(x.stamp, '1');
    assert(!x.reveal);
  }
  const reload = async () => {
    box.get('menu').onclick();
    box.get('options').children[5].onclick();
    await tick();
  };
  stamp = '2';
  state = 'unchecked';
  item(0).ondblclick();
  await tick();
  assert.equal(box.get('toast').textContent, title('deskChanged'));
  assert.equal(item(0).className, 'available');
  await reload();
  assert.equal(item(0).className, 'unchecked');
  assert(mainItem(0).title.includes(title('unchecked')));
  assert.equal(item(0).firstElementChild.tag, 'i');
  item(1).ondblclick();
  assert.equal(launches().length, 9);
  assert.equal(box.get('toast').textContent, title('boxNoLaunch'));
  stall = true;
  stamp = '3';
  state = 'available';
  await reload();
  assert.equal(item(1).className, 'available');
  assert.equal(item(1).firstElementChild.tag, 'i');
  assert(release);
  assert.equal(box.get('toast').hidden, true);
  stall = false;
  stamp = '4';
  state = 'unchecked';
  await reload();
  stamp = '5';
  state = 'available';
  await reload();
  assert.equal(item(1).firstElementChild.src, 'data:image/png;base64,BQ==');
  release();
  await tick();
  assert.equal(item(1).firstElementChild.src, 'data:image/png;base64,BQ==');
  assert.equal(icons().length, 3);
  for (const i of [0, 1]) {
    item(i).ondblclick();
    await tick();
    assert.equal(launches().at(-1).stamp, '5');
  }
  await main.get('organize').onclick();
  const beforeOther = reads();
  await main.run('window.refreshFileSortDesktop()');
  await tick();
  assert.equal(reads(), beforeOther);
  stamp = '6';
  state = 'unchecked';
  await reload();
  assert.equal(item(1).className, 'unchecked');
  stamp = '7';
  state = 'available';
  await reload();
  assert.equal(item(1).className, 'available');
  assert.equal(item(1).firstElementChild.src, 'data:image/png;base64,Bw==');
  console.log(
    locale,
    'Shortcut refresh, stale icon and unchanged rows passed / 快捷方式刷新、旧图标与稳定行通过',
  );
}
(async () => {
  for (const lang of ['zh-CN', 'en']) await scenario(lang);
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
