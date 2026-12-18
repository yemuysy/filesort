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
window.__TAURI__ = {
  core: {
    invoke: async (name, m) => {
      if (name === 'box_action' && m.action === 'id') return 'custom' + pane;
      if (name === 'box_action' && m.action === 'bounds') return { x: 20, y: 20, w: 420, h: 260 };
      if (name === 'box_icons') return [];
      throw Error(name);
    },
  },
};
const sent = [];
window.BroadcastChannel = class {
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
window.addEventListener('load', () => {
  try {
    const get = (id) => document.getElementById(id);
    if (get('name').textContent !== current[locale]) throw Error('name');
    if (get('grid').children.length !== fakeRows.length) throw Error('row count');
    const files = new DataTransfer();
    for (const name of ['Test.lnk', 'Demo.lnk']) files.items.add(new File([''], name));
    const fire = (type) =>
      document.dispatchEvent(new DragEvent(type, { dataTransfer: files, cancelable: true }));
    if (fire('dragover') || fire('drop') || sent.at(-1).names.length !== 2) throw Error('drag');
    window.boxDrop(['a', 'b'], 2);
    if (sent.at(-1).ids.length !== 2) throw Error('native batch');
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
