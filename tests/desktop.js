// Synthetic data only. This test runs outside the packaged application.
const sample = {
  source: 'D:\\Inbox',
  target: 'D:\\Archive',
  skipped: 3,
  rows: [
    ['Design notes.pdf', 'Documents', 804562],
    ['Harbor.jpg', 'Images', 3870000],
    ['Invoice.xlsx', 'Documents', 142700],
    ['Meeting.m4a', 'Audio', 12890000],
    ['Photo.jpg', 'Images', 3870000],
    ['Project.zip', 'Archives', 18370000],
    ['Screenshot 09-30.png', 'Screenshots', 1390000],
    ['Sketch.fig', 'Design', 4670000],
    ['Tutorial.mp4', 'Videos', 76900000],
  ].map(([from, group, size], i) => ({
    from,
    group,
    size,
    to: group + '\\' + from,
    duplicate: [1, 4].includes(i),
    conflict: i === 2,
    digest: (i === 4 ? '1' : String(i)).repeat(64),
  })),
};
let previewError = true,
  moves = 0,
  undos = 0,
  ids = [];
const batch = {
  id: '202612151250001234567890',
  source: sample.source,
  target: sample.target,
  total: 6,
  left: 6,
};
const deskSample = [
  ['Orbit.lnk', 'apps'],
  ['Studio.lnk', 'apps'],
  ['Mail.lnk', 'apps'],
  ['Terminal.lnk', 'apps', true],
  ['Orbit.lnk', 'apps', true],
  ['Reader.lnk', 'apps'],
  ['Canvas.lnk', 'apps'],
  ['Calendar.lnk', 'apps', true],
  ['Archive.lnk', 'apps', false, 'broken'],
  ['Design', 'folders'],
  ['资料', 'folders'],
  ['Projects', 'folders'],
  ['Project notes.pdf', 'documents'],
  ['Schedule.xlsx', 'documents'],
  ['Roadmap.txt', 'documents'],
  ['Field trip.png', 'media'],
  ['Demo.mp4', 'media'],
  ['Guide.url', 'webLinks'],
].map(([name, kind, shared = false, state = 'available'], i) => ({
  id: ((i + 1) * 7).toString(16).padStart(4, '0').padEnd(64, 'a'),
  name,
  kind,
  state,
  public: shared,
  stamp: 'xyz',
}));
let exported,
  restoreText,
  opened = [],
  readError = false;
const win = location.hash.includes('win');
let collected = [];
const bin = {
  name: 'Recycle Bin',
  kind: 'recycleBin',
  id: 'a'.repeat(64),
  stamp: 'b'.repeat(64),
  state: 'available',
  public: false,
  external: false,
};
const binLink = { ...deskSample[0], id: 'c'.repeat(64), name: 'Recycle Bin.lnk' };
const boxMessages = [];
let boxChannel, binAvailable = true;
if (win) {
  window.BroadcastChannel = class {
    constructor() {
      boxChannel = this;
    }
    postMessage(message) {
      boxMessages.push(message);
    }
  };
}
window.sampleSettings = { background: false, collect: false, login: false, menu: false };
window.__TAURI__ = {
  core: {
    invoke: async (cmd, args) => {
      switch (cmd) {
        case 'graphics_mode':
          if (!win || window.failGraphics) throw 'boxSettingFailed';
          if (args.on!==null) window.savedGraphics=args.on;
          return {saved:!!window.savedGraphics,managed:!!window.managedGraphics,requested:false};
        case 'box_settings':
          if (args.action !== 'read') window.sampleSettings[args.action] = args.on;
          return { ...window.sampleSettings };
        case 'box_mode':
          return 'normal';
        case 'release_info':
          return { windows: win };
        case 'tray_language':
          return false;
        case 'box_action':
          return null;
        case 'box_forget':
          return;
        case 'box_collect':
          collected = args.ids;
          return;
        case 'desktop_list':
          if (readError) throw 'deskUnavailable';
          return {
            items: win ? [...deskSample, binLink, ...(binAvailable ? [bin] : [])] : deskSample,
            skipped: 0,
          };
        case 'desktop_open':
          opened.push(args);
          if (args.id === bin.id) {
            if (args.stamp !== bin.stamp || args.reveal) throw 'deskChanged';
          } else if (args.stamp !== 'xyz') throw 'deskChanged';
          return;
        case 'desktop_layout':
          if (args.data === null) return restoreText;
          exported = args.data;
          return '';
        case 'pick':
          return args.input ? sample.source : sample.target;
        case 'preview':
          if (previewError) {
            previewError = false;
            throw 'overlap';
          }
          return sample;
        case 'apply':
          moves++;
          ids = args.ids;
          return { moved: ids.length, errors: [] };
        case 'history':
          return moves ? [batch] : [];
        case 'details':
          return { ...sample, rows: ids.map((i) => sample.rows[i]) };
        case 'undo':
          undos++;
          batch.left = 0;
          return { moved: ids.length, errors: [] };
        case 'progress':
          return [0, 0];
        default:
          throw Error(cmd);
      }
    },
  },
};
window.addEventListener('error', (e) => {
  document.body.dataset.qa = e.message;
});
window.addEventListener('load', async () => {
  const get = (id) => document.getElementById(id),
    check = (b, m) => {
      if (!b) throw Error(m);
    };
  const click = async (id) => {
    get(id).click();
    await new Promise((r) => setTimeout(r, 20));
  };
  try {
    const loc = location.hash.slice(1, 3);
    if (sessionStorage.getItem('verifyDesk')) {
      await new Promise((r) => setTimeout(r, 60));
      check(localStorage.getItem('locale') === loc && get('lang').value === loc, 'saved language');
      check(
        !get('deskPanel').hidden &&
          document.querySelectorAll('[data-key^=custom] .deskTile').length === (win ? 5 : 4),
        'saved view',
      );
      check(
        get('deskScroll').scrollWidth <= get('deskScroll').clientWidth &&
          document.documentElement.scrollWidth <= innerWidth,
        'width',
      );
      if (win) {
        const restored = document.querySelector('[data-id="' + bin.id + '"] strong');
        check(restored?.textContent === (loc === 'zh' ? '回收站' : 'Recycle Bin'), 'bin restored');
      }
      check(!opened.length, 'no auto launch');
      document.body.dataset.qa = 'pass';
      return;
    }
    if (!sessionStorage.getItem('saved')) {
      get('lang').value = loc;
      get('lang').dispatchEvent(new Event('change'));
      sessionStorage.setItem('saved', '1');
      location.reload();
      return;
    }
    check(get('lang').value === loc, 'remembered locale');
    check(!get('appSettings').open && !get('openSettings').hidden,'settings entry');
    get('openSettings').focus();
    await click('openSettings');
    check(get('appSettings').open && get('lang').closest('dialog')===get('appSettings'),'settings grouping');
    check(!get('boxPrefs').hidden===win,'desktop integration platform');
    check(get('appSettings').scrollWidth<=get('appSettings').clientWidth,'settings width');
    check(get('versionButton').parentElement===get('prefLinks'),'version entry');
    if(win){
      check(!get('software').checked&&!get('software').disabled,'render default');
      await click('software');
      check(get('software').checked&&get('graphicsState').textContent,'pending restart');
      window.failGraphics=true;
      await click('software');
      check(get('prefAlert').textContent&&get('software').checked,'restore on failure');
      window.failGraphics=false;
      await click('software');
      check(!get('software').checked&&!get('graphicsState').textContent,'render revert');
      await click('boxPrefs');
      check(get('deskDialog').open&&get('desktopLayer')&&!get('desktopLayer').checked,'desktop settings');
      document.querySelector('#deskDialog [data-do="close"]').click();
      check(get('appSettings').open,'back to settings');
    }else check(get('graphics').hidden,'omit unsupported graphics');
    await click('finishPrefs');
    check(!get('appSettings').open&&document.activeElement===get('openSettings'),'settings return');
    for (const opts of [{ isComposing: true }, { keyCode: 229 }, { repeat: true }]) {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: ',', ctrlKey: true, ...opts }));
      check(!get('appSettings').open, 'IME Ctrl comma ' + JSON.stringify(opts));
      document.dispatchEvent(new KeyboardEvent('keyup', { key: ',' }));
    }
    document.dispatchEvent(new KeyboardEvent('keydown',{key:',',ctrlKey:true}));
    check(get('appSettings').open,'Ctrl comma');
    get('lang').value = loc === 'zh' ? 'en' : 'zh';
    get('lang').dispatchEvent(new Event('change'));
    check(get('title').textContent === (loc === 'en' ? '文件归档' : 'Organize files'), 'switch');
    get('lang').value = loc;
    get('lang').dispatchEvent(new Event('change'));
    check(localStorage.getItem('locale') === loc, 'locale');
    await click('finishPrefs');
    check(get('title').textContent === (loc === 'zh' ? '文件归档' : 'Organize files'), 'title');
    check(get('action').disabled, 'precondition');
    await click('source');
    await click('target');
    await click('action');
    check(
      get('notice').textContent.includes(loc === 'zh' ? '上级目录' : 'parent'),
      'translated error',
    );
    await click('action');
    check(get('rows').children.length === 9, 'preview');
    check(previewTimer === null, 'no deadline when off');
    get('schedule').value = 'timer';
    get('schedule').dispatchEvent(new Event('change'));
    check(previewTimer !== null && nextPreview > Date.now() + 290000, 'five minute deadline');
    get('schedule').value = 'watch';
    get('schedule').dispatchEvent(new Event('change'));
    check(previewTimer !== null && nextPreview <= Date.now() + 60000, 'one minute deadline');
    const initialDeadline = nextPreview;
    get('search').value = 'Notes';
    get('search').dispatchEvent(new Event('input'));
    check(previewTimer === null, 'filter suspends timer');
    get('search').value = '';
    get('search').dispatchEvent(new Event('input'));
    check(previewTimer !== null && nextPreview === initialDeadline, 'return to same deadline');
    nextPreview = 0;
    await scheduledPreview();
    check(moves === 0 && !get('pauseAuto').hidden, 'preview without moves');
    await click('pauseAuto');
    check(get('schedule').value === 'off' && previewTimer === null, 'pause releases timer');
    await click('duplicates');
    check(get('rows').children.length === 2, 'duplicates');
    await click('organize');
    await click('conflicts');
    check(get('rows').children.length === 1, 'conflicts');
    await click('all');
    get('columns').querySelector('input').click();
    check(document.querySelectorAll('tbody input:checked').length === 6, 'selection');
    await click('duplicates');
    await click('action');
    check(get('review').open && get('files').children.length === 6, 'review');
    await click('cancel');
    check(!moves, 'cancel');
    await click('action');
    await click('yes');
    check(moves === 1 && ids.join(',') === '0,3,5,6,7,8', 'apply');
    await click('cancel');
    get('rows').querySelector('button').click();
    await new Promise((r) => setTimeout(r, 30));
    check(get('review').open, 'undo preview');
    await click('yes');
    check(undos === 1, 'undo');
    await click('cancel');
    if (!location.hash.includes('history')) {
      await click('organize');
      if (location.hash.includes('preview')) {
        await click('action');
        get('rows').querySelector('input').click();
      }
    }
    if (location.hash.includes('desk')) {
      const query = (s) => document.querySelector(s);
      const fire = (el, name) => el.dispatchEvent(new Event(name));
      const act = (key) => query('#deskDialog [data-do="' + key + '"]').click();
      const tiles = () => document.querySelectorAll('.deskTile');
      const field = get('deskSearch'),
        scope = get('deskScope');
      const custom = () => query('[data-key^=custom]');
      const zh = loc === 'zh';
      document.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'D', ctrlKey: true, shiftKey: true }),
      );
      await new Promise((r) => setTimeout(r, 30));
      if (win) {
        check(tiles().length === 0 && scope.hidden && !query('[data-key=apps]'), 'empty boxes');
        await click('boxMenu');
        act('boxSystemOptions');
        await new Promise((r) => setTimeout(r, 25));
        check(get('desktopLayer').type === 'checkbox', 'native layer opt in');
        check(get('deskFields').textContent.includes(zh ? '系统排序' : 'system sorting'), 'layer disclosure');
        for (let i = 0; i < 4; i++) {
          const opt = () => document.querySelectorAll('.boxSwitch input')[i];
          check(!opt().checked, 'off by default');
          opt().click();
          await new Promise((r) => setTimeout(r, 25));
          check(opt().checked, 'enabled');
          opt().click();
          await new Promise((r) => setTimeout(r, 25));
          check(!opt().checked, 'revoked');
        }
        act('close');
        await click('newGroup');
        const key = custom().dataset.key;
        check(!get('deskDialog').open && boxHub.has(key), 'immediate box');
        const expected = zh ? '日常' : 'Everyday';
        const editEntry = () => custom().querySelector('.deskHead .more');
        editEntry().focus();
        editEntry().click();
        const previous = custom().querySelector('.fold strong').textContent;
        const write = Storage.prototype.setItem;
        try {
          Storage.prototype.setItem = function (name, value) {
            if (name === 'filesort.desktop.v1') throw Error('synthetic write failure');
            write.call(this, name, value);
          };
          get('deskName').value = expected;
          act('deskSave');
          check(get('deskDialog').open && get('deskAlert').textContent, 'write failure');
          check(document.activeElement === get('deskName'), 'retry focus');
        } finally {
          Storage.prototype.setItem = write;
        }
        const commit = checkNameInput(get('deskName'), get('deskDialog'), expected);
        check(custom().querySelector('.fold strong').textContent === previous, 'premature Windows rename');
        commit();
        check(custom().querySelector('.fold strong').textContent === expected, 'Windows rename');
        check(document.activeElement === editEntry(), 'rename focus');
        check(desktopPane.rename(key, expected), 'rename');
        const message = async (data) => {
          boxChannel.onmessage({ data: { key, ...data } });
          await new Promise((r) => setTimeout(r, 25));
        };
        const binTile = () => query('[data-id="' + bin.id + '"]');
        const binName = zh ? '回收站' : 'Recycle Bin';
        await message({ action: 'drop', ids: [bin.id] });
        check(tiles().length === 1 && collected[0] === bin.id, 'bin as first native drop');
        check(binTile().querySelector('strong').textContent === binName, 'localized bin');
        check(
          binTile().querySelector('small').textContent === (zh ? '系统项目' : 'System item'),
          'virtual source',
        );
        get('lang').value = zh ? 'en' : 'zh';
        fire(get('lang'), 'change');
        check(binTile().textContent.includes(zh ? 'Recycle Bin' : '回收站'), 'bin language switch');
        get('lang').value = loc;
        fire(get('lang'), 'change');
        field.value = binName;
        fire(field, 'input');
        check(tiles().length === 1, 'search bin');
        field.value = '';
        fire(field, 'input');
        binTile().querySelector('.more').click();
        check(!query('#deskDialog [data-do=deskReveal]'), 'no containing folder for bin');
        act('deskOpen');
        check(opened.at(-1)?.id === bin.id && !opened.at(-1).reveal, 'open bin');
        await message({ action: 'transfer', ids: [bin.id], dest: null });
        check(!binTile() && !collected.length, 'release last bin');
        await message({ action: 'names', names: ['Recycle Bin'] });
        check(collected[0] === binLink.id && !binTile(), 'file name cannot select system item');
        await message({ action: 'transfer', ids: [binLink.id], dest: null });
        binAvailable = false;
        await message({ action: 'addRecycleBin' });
        check(boxMessages.at(-1).error === 'boxBinUnavailable', 'missing bin');
        binAvailable = true;
        await message({ action: 'addRecycleBin', ids: [binLink.id] });
        check(tiles().length === 1 && !!binTile(), 'menu resolves native bin');
        await message({ action: 'addRecycleBin' });
        check(tiles().length === 1 && collected.length === 1, 'no duplicate bin');
        const other = desktopPane.emptyBox();
        await boxHub.show(other);
        await message({ key: other, action: 'addRecycleBin' });
        check(binTile().closest('section').dataset.key === other, 'move bin between boxes');
        await message({ key: other, action: 'transfer', ids: [bin.id], dest: key });
        check(tiles().length === 1 && binTile().closest('section').dataset.key === key, 'return bin');
        await boxHub.toggle(other);
        desktopPane.layouts();
        act('deskExport');
        await new Promise((r) => setTimeout(r, 25));
        const layout = JSON.parse(exported);
        check(
          layout.version === 1 && layout.groups.filter((g) => g.ids.includes(bin.id)).length === 1 &&
            !exported.includes('Recycle Bin') && !exported.includes('回收站') &&
            !exported.includes(bin.stamp),
          'bin layout only stores ID',
        );
        await message({ action: 'transfer', ids: [bin.id], dest: null });
        restoreText = exported;
        desktopPane.layouts();
        act('deskRestore');
        await new Promise((r) => setTimeout(r, 25));
        act('deskRestore');
        check(!!binTile(), 'bin import');
        check(desktopPane.transfer([bin.id], null), 'remove bin after import');
        const links = deskSample.slice(0, 4).map((i) => i.id);
        check(desktopPane.transfer(links, key), 'batch');
        await new Promise((r) => setTimeout(r, 20));
        check(tiles().length === 4 && collected.length === 4, 'collected');
        const first = deskSample[0];
        const original = { ...first };
        // The IPC payload is copied across the real WebView boundary.
        deskSample[0] = { ...first, state: 'unchecked', stamp: 'unregistered' };
        await message({ action: 'main' });
        const subtitle = () => query('[data-id="' + first.id + '"] small').textContent;
        check(subtitle() === (zh ? '目标未核实' : 'Target unverified'), 'recheck when showing');
        readError = true;
        await message({ action: 'main' });
        check(!get('notice').hidden && collected.length === 4 && tiles().length === 4,
          'keep boxes on transient errors');
        readError = false;
        deskSample[0] = original;
        await window.refreshFileSortDesktop();
        check(get('notice').hidden && subtitle() !== (zh ? '目标未核实' : 'Target unverified'),
          'restore a verified link on reopen');
        await boxHub.toggle(key);
        await new Promise((r) => setTimeout(r, 20));
        check(collected.length === 0 && tiles().length === 4, 'closed keeps contents');
        await boxHub.toggle(key);
        await new Promise((r) => setTimeout(r, 20));
        check(collected.length === 4, 'reopened');
        await message({ action: 'addRecycleBin' });
        check(tiles().length === 5 && collected.includes(bin.id), 'bin alongside shortcuts');
        check(!query('[data-key=documents]') && !query('[data-key=folders]'), 'custom only');
        sessionStorage.setItem('verifyDesk', '1');
        location.reload();
        return;
      }
      check(!get('deskPanel').hidden && tiles().length === 18 && opened.length === 0, 'desk');
      check(get('title').textContent === (zh ? '桌面' : 'Desktop'), 'desktop title');
      field.value = 'Orbit';
      fire(field, 'input');
      check(tiles().length === 2, 'same name');
      scope.value = 'public';
      fire(scope, 'change');
      check(tiles().length === 1, 'public');
      field.value = '';
      fire(field, 'input');
      scope.value = 'broken';
      fire(scope, 'change');
      check(tiles().length === 1, 'broken');
      query('.broken .deskLaunch').click();
      check(query('#deskDialog [data-do=deskOpen]').disabled, 'disabled');
      act('deskReveal');
      check(opened.length === 1 && opened[0].reveal, 'reveal');
      scope.value = 'all';
      fire(scope, 'change');
      query('.deskLaunch').click();
      check(opened.length === 2 && !opened[1].reveal, 'open');
      await click('newGroup');
      get('deskName').value = 'Folders';
      act('deskSave');
      check(get('deskAlert').textContent.length > 0, 'name conflict');
      const confirmName = checkNameInput(get('deskName'), get('deskDialog'), zh ? '常用' : 'Favorites');
      check(!custom(), 'premature creation');
      confirmName();
      check(!!custom(), 'created');
      query('.deskTile .more').click();
      get('deskDestination').value = custom().dataset.key;
      act('deskSave');
      check(custom().querySelectorAll('.deskTile').length === 1, 'moved');
      const transfer = new DataTransfer();
      const drag = (node, type) =>
        node.dispatchEvent(
          new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: transfer }),
        );
      for (let i = 0; i < 3; i++) {
        drag(query('[data-key=apps] .deskTile'), 'dragstart');
        drag(custom(), 'dragover');
        drag(custom(), 'drop');
      }
      check(custom().querySelectorAll('.deskTile').length === 4, 'drag');
      query('.deskLaunch').dispatchEvent(
        new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true }),
      );
      check(tiles()[1].dataset.id === deskSample[0].id, 'keyboard reorder');
      custom().querySelector('.fold').click();
      check(tiles().length === 14, 'fold');
      field.value = 'Orbit';
      fire(field, 'input');
      check(tiles().length === 2, 'folded search');
      field.value = '';
      fire(field, 'input');
      custom().querySelector('.fold').click();
      await click('layoutMenu');
      act('deskExport');
      await new Promise((r) => setTimeout(r, 30));
      check(exported && !exported.includes('.lnk'), 'layout privacy');
      const restore = async (text) => {
        restoreText = text;
        await click('layoutMenu');
        act('deskRestore');
        await new Promise((r) => setTimeout(r, 30));
      };
      await restore('{"version":1,"groups":[]}');
      check(
        !!custom() && get('notice').textContent.includes(zh ? '无效' : 'Invalid'),
        'bad layout',
      );
      await click('layoutMenu');
      act('deskReset');
      act('cancel');
      check(!!custom(), 'cancel reset');
      await click('layoutMenu');
      act('deskReset');
      act('deskReset');
      check(!custom(), 'reset');
      await restore(exported);
      act('cancel');
      check(!custom(), 'cancel import');
      await restore(exported);
      act('deskRestore');
      check(!!custom(), 'restore');
      readError = true;
      await click('refresh');
      check(get('notice').textContent.includes(zh ? '无法读取' : 'Cannot read'), 'unavailable');
      readError = false;
      await click('refresh');
      check(tiles().length === 18, 'refresh');
      check(moves === 1 && undos === 1 && opened.length === 2, 'isolation');
      sessionStorage.setItem('verifyDesk', 'yes');
      location.reload();
      return;
    }
    check(document.documentElement.scrollWidth <= innerWidth, 'width');
    document.body.dataset.qa = 'pass';
  } catch (e) {
    document.body.dataset.qa = String(e);
  }
});
