// This script runs only in a scratch browser copy, never in a packaged webview.
const locale = location.hash.startsWith('#zh') ? 0 : 1;
const samples = [
  [
    '开发',
    'Development',
    ['DevPanel', 'Studio', 'Notes', 'Git', 'Docs', 'Bridge', 'Models', 'AutoFlow'],
  ],
  ['系统工具', 'System tools', ['Tools', 'Vault', 'Search', 'Settings', 'Storage', 'Capture']],
  ['日常', 'Everyday', ['Media', 'Writer', 'Browser', 'Mail', 'Read']],
  ['文件', 'Files', ['Notes.txt', 'Demo.pdf', 'Project', 'Slides', 'Table.csv', 'README']],
];
const pane = Number(location.hash.split('-').at(-1)) || 0;
const current = samples[pane];
const fakeRows = current[2].map((name, i) => ({
  name,
  id: 'abc' + i,
  stamp: 'sample',
  kind: 'apps',
  state: 'available',
  public: false,
}));
const recycle = {
  name: 'Recycle Bin',
  kind: 'recycleBin',
  id: 'e'.repeat(64),
  stamp: 'a'.repeat(64),
  state: 'available',
  public: false,
  external: false,
};
let binOpens = 0, binIcons = 0, channel;
let iconBatch;
const sampleIcon = Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII='), (c) => c.charCodeAt(0));
window.__TAURI__ = {
  core: {
    invoke: async (name, m) => {
      if (name === 'box_action' && m.action === 'id') return 'custom' + pane;
      if (name === 'box_action' && m.action === 'bounds') return { x: 20, y: 20, w: 420, h: 260 };
      if (name === 'box_action' && m.action === 'target') return target;
      if (name === 'box_drag_watch') return watchResult;
      if (name === 'box_icons') {
        if (iconBatch) return iconBatch(m.ids);
        if (!m.ids.includes(recycle.id)) return [];
        binIcons++;
        const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
        return [[recycle.id, Array.from(atob(png), (c) => c.charCodeAt(0))]];
      }
      if (name === 'desktop_open' && m.id === recycle.id && m.stamp === recycle.stamp && !m.reveal) {
        binOpens++;
        return;
      }
      throw Error(name);
    },
  },
};
let target = 'desktop';
let watchResult = null;
const sent = [];
window.BroadcastChannel = class {
  constructor() {
    channel = this;
  }
  postMessage(m) {
    sent.push(m);
    if (m.action === 'ready')
      this.onmessage({
        data: {
          type: 'state',
          key: m.key,
          lang: locale,
          group: { name: current[locale] },
          rows: fakeRows,
          choices: [],
        },
      });
  }
};
window.addEventListener('load', async () => {
  try {
    // Headless browsers may clamp their outer width. Exercise the requested
    // content width even if both test windows start at the same size.
    if (location.hash.includes('slider')) {
      const width = locale ? 500 : 330;
      document.body.style.width = width + 'px';
      if (document.body.offsetWidth !== width) throw Error('box content width');
    }
    const get = (id) => document.getElementById(id);
    if (get('name').textContent !== current[locale]) throw Error('name');
    if (get('grid').children.length !== fakeRows.length) throw Error('row count');
    const item = get('grid').querySelector('button');
    item.setPointerCapture = () => {};
    item.hasPointerCapture = () => true;
    item.releasePointerCapture = () => {};
    const start = { button: 0, pointerId: 1, clientX: 30, clientY: 60 };
    const outside = { ...start, clientX: innerWidth + 120 };
    const out = async (dest) => {
      target = dest;
      item.onpointerdown(start);
      item.onpointermove(outside);
      await item.onpointerup(outside);
    };
    await out('desktop');
    if (sent.at(-1).action !== 'transfer' || sent.at(-1).dest !== null) throw Error('return item');
    await out('custom2');
    if (sent.at(-1).dest !== 'custom2') throw Error('cross box');
    const n = sent.length;
    await out(null);
    if (sent.length !== n) throw Error('ignored other app');
    item.onpointerdown(start);
    item.onpointermove(outside);
    item.onpointercancel();
    await item.onpointerup(outside);
    if (sent.length !== n) throw Error('cancelled');
    const mouse = { ...start, pointerType: 'mouse' };
    target = 'desktop';
    item.onpointerdown(mouse);
    item.onpointermove(outside);
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await item.onpointerup(outside);
    if (sent.length !== n) throw Error('escape');
    watchResult = { dest: 'desktop', moved: true };
    item.onpointerdown(mouse);
    item.onpointermove(outside);
    item.onlostpointercapture(mouse);
    await new Promise((r) => setTimeout(r, 90));
    if (sent.length !== n + 1 || sent.at(-1).dest !== null) throw Error('missing mouse up');
    item.onpointerdown(mouse);
    item.onpointermove(outside);
    await item.onpointerup(outside);
    await new Promise((r) => setTimeout(r, 90));
    if (sent.length !== n + 2) throw Error('duplicate release');
    const files = new DataTransfer();
    for (const name of ['Test.lnk', 'Demo.lnk']) files.items.add(new File([''], name));
    const fire = (type) =>
      document.dispatchEvent(new DragEvent(type, { dataTransfer: files, cancelable: true }));
    if (fire('dragover') || fire('drop') || sent.at(-1).names.length !== 2) throw Error('drag');
    window.boxDrop(['a', 'b'], 2);
    if (sent.at(-1).ids.length !== 2) throw Error('native batch');
    const key = 'custom' + pane;
    const show = (rows, binOwner, revision = 1) =>
      channel.onmessage({
        data: {
          type: 'state', key, lang: locale, group: { name: current[locale] },
          rows, choices: [], binOwner, revision,
        },
      });
    const command = (text) =>
      [...get('options').querySelectorAll('button')].find((b) => b.textContent === text);
    const addBin = locale ? 'Add Recycle Bin' : '添加回收站';
    get('menu').click();
    command(addBin).click();
    if (sent.at(-1).action !== 'addRecycleBin') throw Error('menu add bin');
    show(fakeRows, 'custom99');
    get('menu').click();
    command(locale ? 'Move Recycle Bin Here' : '将回收站移到此格子').click();
    if (sent.at(-1).action !== 'addRecycleBin') throw Error('menu move bin');
    window.boxDrop([recycle.id], 1);
    if (sent.at(-1).ids?.[0] !== recycle.id) throw Error('native bin drop');
    show([recycle], key);
    await new Promise((r) => setTimeout(r, 10));
    const binButton = () => get('grid').querySelector('button');
    if (!binButton().title.includes(locale ? 'Recycle Bin · System item' : '回收站 · 系统项目'))
      throw Error('localized bin title');
    if (!binButton().querySelector('img') || binIcons !== 1) throw Error('load bin icon');
    show([recycle], key);
    if (binIcons !== 1) throw Error('reuse bin icon');
    show([recycle], key, 2);
    if (binIcons !== 2) throw Error('refresh bin icon');
    binButton().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    binButton().setPointerCapture = () => {};
    binButton().onpointerdown(start);
    await binButton().onpointerup(start);
    binButton().dispatchEvent(new MouseEvent('dblclick'));
    if (binOpens !== 2) throw Error('open bin by keyboard and double click');
    get('menu').click();
    if (!command(addBin)?.disabled) throw Error('no duplicate bin');
    get('close').click();
    binButton().dispatchEvent(new MouseEvent('contextmenu', { cancelable: true }));
    if (command(locale ? 'Open containing folder' : '打开所在文件夹')) throw Error('reveal bin');
    command(locale ? 'Remove from box' : '移出格子').click();
    if (sent.at(-1).dest !== null || sent.at(-1).ids[0] !== recycle.id) throw Error('release bin');
    const next = () => new Promise((resolve) => setTimeout(resolve, 10));
    const row = { ...fakeRows[0], id: 'sample0' };
    let replies = [];
    iconBatch = (ids) => new Promise(resolve => replies.push(() => resolve(ids.map(id => [id, sampleIcon]))));
    show([row]);
    const same = get('grid').querySelector('button');
    same.focus();
    show([{ ...row }]);
    if (document.activeElement !== same || get('grid').firstElementChild !== same)
      throw Error('unchanged box must retain focused node');
    if (replies.length !== 1) throw Error('duplicate icon request');
    show([]);
    show([row]);
    if (replies.length !== 2) throw Error('request after reentry');
    replies[0]();
    await next();
    if (get('grid').querySelector('img')) throw Error('stale icon after reentry');
    replies[1]();
    await next();
    show([row]);
    if (replies.length !== 2 || !get('grid').querySelector('img')) throw Error('missing cached icon');
    show([{ ...row, state: 'broken' }]);
    if (get('grid').querySelector('img')) throw Error('broken icon retained');
    show([row]);
    if (replies.length !== 3) throw Error('did not evict unavailable icon');
    show([{ ...row, stamp: 'changed' }]);
    replies[2]();
    await next();
    if (get('grid').querySelector('img')) throw Error('stale stamp accepted');
    replies[3]();
    await next();
    show([]);
    let sizes = [];
    iconBatch = async (ids) => {
      sizes.push(ids.length);
      return ids.map(id => [id, sampleIcon]);
    };
    const many = Array.from({length: 135}, (_, i) => ({...row, id: 'demo' + i}));
    show(many);
    await next();
    const bigGrid = get('grid');
    const total = () => sizes.reduce((a, b) => a + b, 0);
    const shown = () => bigGrid.querySelectorAll('img').length;
    const later = () => new Promise(resolve => setTimeout(resolve, 80));
    const initial = shown();
    if (!initial || initial >= many.length || initial !== total() ||
        !bigGrid.firstElementChild.querySelector('img') ||
        bigGrid.lastElementChild.querySelector('img'))
      throw Error('offscreen icons loaded');
    bigGrid.scrollTop = bigGrid.scrollHeight;
    bigGrid.dispatchEvent(new Event('scroll'));
    await later();
    if (!bigGrid.lastElementChild.querySelector('img') ||
        bigGrid.firstElementChild.querySelector('img') || shown() >= many.length)
      throw Error('offscreen icons not evicted');
    const atEnd = total();
    document.body.dataset.visibleStart = initial;
    document.body.dataset.visibleEnd = shown();
    get('fold').click();
    show([...many, { ...row, id: 'tail' }]);
    await later();
    if (shown() || total() !== atEnd) throw Error('folded box loaded icons');
    get('fold').click();
    await later();
    if (!shown() || total() <= atEnd) throw Error('unfold failed to load icons');
    if (sizes.some(n => n > 64)) throw Error('unbounded icon request');
    // Force a tall viewport to keep coverage of multi-batch IPC, independent
    // of the short, scrolling fixture above.
    show([]);
    bigGrid.scrollTop = 0;
    bigGrid.getBoundingClientRect = () => ({top: 0, bottom: 50000, height: 50000});
    sizes = [];
    show(many);
    await next();
    delete bigGrid.getBoundingClientRect;
    if (String(sizes) !== '64,64,7' || shown() !== 135) throw Error('bounded icon batches');
    const beforeReset = total();
    show([]);
    show(many.slice(0, 1));
    await next();
    if (total() !== beforeReset + 1) throw Error('cache survived move out');
    // An in-flight reply cannot fill a closed or newly reopened box.
    show([]);
    const savedBatch = iconBatch, waits = [];
    iconBatch = ids => new Promise(resolve => waits.push(() => resolve(ids.map(id => [id, sampleIcon]))));
    show([row]);
    get('fold').click();
    get('fold').click();
    if (waits.length !== 2) throw Error('reopen must issue a new request');
    waits[0]();
    await next();
    if (shown()) throw Error('pre-fold icon was accepted');
    waits[1]();
    await next();
    if (shown() !== 1) throw Error('reopened icon missing');
    iconBatch = savedBatch;
    // A single changed shortcut or shell refresh must not tear down siblings.
    {
      const host = get('grid');
      const one = many[0], two = many[1], three = many[2];
      show([one, two, three, recycle], key, 10);
      await next();
      const held = host.children[1], other = host.children[2];
      const image = held.firstElementChild;
      held.focus();
      const changed = { ...one, state: 'unchecked', stamp: 'new-target' };
      show([changed, two, three, recycle], key, 11);
      await next();
      if (host.children[1] !== held || held.firstElementChild !== image ||
          host.children[2] !== other || document.activeElement !== held)
        throw Error('unrelated shortcut refresh discarded the focused button');
      if (host.firstElementChild.querySelector('img') ||
          host.firstElementChild.className !== 'unchecked')
        throw Error('target state did not invalidate one icon');
      let captured = false;
      held.setPointerCapture = () => { captured = true; };
      held.hasPointerCapture = () => captured;
      held.releasePointerCapture = () => { captured = false; };
      const changes = new MutationObserver(() => {});
      changes.observe(host, { childList: true });
      held.onpointerdown(start);
      held.onpointermove(outside);
      show([three, one, two], undefined, 12);
      if (!captured || host.children[2] !== held || document.activeElement !== held ||
          changes.takeRecords().some(r => [...r.removedNodes].includes(held)))
        throw Error('detached the drag source during reorder');
      changes.disconnect();
      target = 'custom2';
      const count = sent.length;
      await held.onpointerup(outside);
      if (captured || sent.length !== count + 1 || sent.at(-1).ids[0] !== two.id ||
          sent.at(-1).dest !== 'custom2') throw Error('active gesture did not survive reorder');
      const move = key => held.dispatchEvent(new KeyboardEvent('keydown', { altKey: true, key }));
      move('ArrowLeft');
      if (sent.at(-1).before !== one.id) throw Error('stale keyboard index after reorder');
      show([two, three, one]);
      move('ArrowRight');
      if (sent.at(-1).before !== one.id || sent.at(-1).dest !== key)
        throw Error('stale keyboard index after insertion');
      held.onpointerdown(start);
      held.onpointermove(outside);
      show([three, one]);
      const before = sent.length;
      await held.onpointerup(outside);
      if (captured || sent.length !== before) throw Error('removed drag source committed');
      show([]);
    }
    iconBatch = null;
    show(fakeRows);
    get('menu').focus();
    get('menu').click();
    get('options').children[1].click();
    const renameCount = () => sent.filter((m) => m.action === 'rename').length;
    const prior = renameCount();
    const candidate = locale ? 'New title' : '中文名称';
    const confirmName = checkNameInput(get('options').querySelector('input'), get('panel'), candidate);
    if (renameCount() !== prior) throw Error('premature rename');
    confirmName();
    if (document.activeElement !== get('menu')) throw Error('rename focus');
    if (sent.at(-1).name !== candidate || renameCount() !== prior + 1) throw Error('rename count');
    get('name').dispatchEvent(new Event('dblclick'));
    get('options').querySelector('input').value = 'Demo';
    get('options').querySelector('button').click();
    if (sent.at(-1).name !== 'Demo') throw Error('rename');
    get('menu').click();
    get('options').querySelector('button').click();
    const range = get('tint');
    for (const n of [0, 90, 58]) {
      range.value = String(n);
      range.dispatchEvent(new Event('input'));
      if (
        Math.abs(
          parseFloat(document.documentElement.style.getPropertyValue('--alpha')) - (100 - n) / 100,
        ) > 0.001
      )
        throw Error('alpha');
      if (localStorage.getItem('boxTint.custom' + pane) !== String(n)) throw Error('storage');
      if (getComputedStyle(get('grid')).opacity !== '1') throw Error('dimmed content');
    }
    if (!location.hash.includes('slider')) get('close').click();
    if (document.documentElement.scrollWidth > innerWidth) throw Error('overflow');
    document.body.dataset.qa = 'pass';
  } catch (e) {
    document.body.dataset.qa = String(e);
  }
});
