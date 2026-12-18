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
window.__TAURI__ = {
  core: {
    invoke: async (cmd, args) => {
      switch (cmd) {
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
    if (!sessionStorage.getItem('saved')) {
      get('lang').value = loc;
      get('lang').dispatchEvent(new Event('change'));
      sessionStorage.setItem('saved', '1');
      location.reload();
      return;
    }
    check(get('lang').value === loc, 'remembered locale');
    get('lang').value = loc === 'zh' ? 'en' : 'zh';
    get('lang').dispatchEvent(new Event('change'));
    check(get('title').textContent === (loc === 'en' ? '文件归档' : 'Organize files'), 'switch');
    get('lang').value = loc;
    get('lang').dispatchEvent(new Event('change'));
    check(localStorage.getItem('locale') === loc, 'locale');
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
    get('schedule').value='watch'
    nextPreview=0
    await scheduledPreview()
    check(moves===0&&!get('pauseAuto').hidden,'preview without moves')
    await click('pauseAuto')
    check(get('schedule').value==='off','pause')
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
    check(document.documentElement.scrollWidth <= innerWidth, 'width');
    document.body.dataset.qa = 'pass';
  } catch (e) {
    document.body.dataset.qa = String(e);
  }
});
