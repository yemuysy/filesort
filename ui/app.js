'use strict';
const $ = (id) => document.getElementById(id);
const icons = {
  doc: "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h4",picture:"M3 4h18v16H3zM3 16l5-5 4 4 3-3 6 6M15 8a1 1 0 1 1 2 0 1 1 0 1 1-2 0",
  recycleBin: 'M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  monitor:'M3 4h18v13H3zM12 17v4m-5 0h10',
  plus:'M12 5v14M5 12h14',
  layout:'M4 7h9m4 0h3M4 17h3m4 0h9M13 4v6m-6 4v6',
  more:'M5 12h.1M12 12h.1M19 12h.1',
  down:'M5 9l7 7 7-7',
  tree: 'M5 4v13h5M5 8h5m0-3h10v6H10zM10 14h10v6H10z',
  right: 'M9 5l7 7-7 7',
  copy: 'M8 8h12v13H8zM4 16V4h12',
  box: 'M3 5h18v4H3zM5 9v11h14V9m-9 4h4',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6l3 1',
  folder: 'M2 6h8l2 2h10l-2 11H4zM3 10h18',
  sidebar: 'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',

  globe: 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20',
  refresh: 'M20 11A8 8 0 1 0 18 18M20 5v6h-6',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  layers: 'M12 3 2 8l10 5 10-5zM2 12l10 5 10-5M2 16l10 5 10-5',
};
function icon(e, name) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg'),
    path = document.createElementNS(ns, 'path');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  path.setAttribute('d', icons[name]);
  svg.append(path);
  e.replaceChildren(svg);
  return e;
}
function el(tag, txt, cls) {
  const n = document.createElement(tag);
  if (txt !== undefined) n.textContent = txt;
  if (cls) n.className = cls;
  return n;
}
const invoke = (cmd, args = {}) => window.__TAURI__.core.invoke(cmd, args);
let lang,
  source = '',
  target = '',
  plan = null,
  batches = [],
  view = 'organize',
  group = '',
  tab = 'all',
  busy = false,
  error = '';
const chosen = new Set();
const t = (key, data = {}) =>
  ((data.n === 1 && messages[key + 'One']) || messages[key] || messages.failed)[lang].replace(
    /\{(\w+)\}/g,
    (_, k) => data[k],
  );
const say = (id, txt) => ($(id).textContent = txt);
const label = (n, txt) => {
  n.title = txt;
  n.setAttribute('aria-label', txt);
};
const size = (n) => {
  let i = 0;
  while (n >= 1024 && i < 4) {
    i++;
    n /= 1024;
  }
  return +n.toFixed(1) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB'][i];
};
const ready = (r) => !r.conflict && !r.duplicate;
const setup = () => view === 'organize' && !plan;
const path = (dir, name) => dir + (dir.includes('\\') ? '\\' : '/') + name;
function translate() {
  const pref = $('lang').value;
  lang = (pref === 'auto' ? navigator.language : pref).startsWith('zh') ? 0 : 1;
  document.documentElement.lang = lang ? 'en' : 'zh-CN';
  document.querySelectorAll('[data-t]').forEach((n) => (n.textContent = t(n.dataset.t)));
  draw();
}
function focusView(next, category = '') {
  view = next;
  try { localStorage.setItem('desk.start', String(next==='desktop')); } catch {}
  group = category;
  tab = 'all';
  $('search').value = '';
  $('scroll').scrollTop = 0;
}
function discard() {
  clearPreviewTimer();
  plan = null;
  chosen.clear();
  focusView('organize');
}
function draw() {
  armPreview();
  const hist = view === 'history',
    start = setup(),
    rows = plan?.rows || [];
  $('notice').hidden = !error;
  say('notice', error ? t(error) : '');
  label($('side'), t($('sidebar').hidden ? 'show' : 'hide'));
  for (const id of ['organize', 'history', 'duplicates', 'desktop']) {
    $(id).classList.toggle('selected', id === view && !group);
    $(id).setAttribute('aria-pressed', String(id === view && !group));
  }
  $('duplicates').disabled = !plan;
  say('dups', plan ? rows.filter((r) => r.duplicate).length : '');
  $('groups').replaceChildren();
  if (plan) {
    $('groups').append(el('h3', t('category')));
    const counts = new Map();
    for (const r of rows) counts.set(r.group, (counts.get(r.group) || 0) + 1);
    for (const [key, n] of counts) {
      const b = el('button', undefined, 'host' + (group === key ? ' selected' : ''));
      b.append(icon(el('i'), 'folder'), el('span', t(key)), el('small', n));
      b.onclick = () => navigate('organize', key);
      $('groups').append(b);
    }
  }
  say('title', t(group || (view === 'organize' && plan ? 'review' : view)));
  $('setup').hidden = !start;
  const desk = view==='desktop';
  $('content').hidden = start || desk;
  $('deskPanel').hidden = !desk;
  $('newGroup').hidden = !desk;
  $('action').hidden = hist || desk;
  $('refresh').hidden = start;
  $('refresh').lastElementChild.textContent = t(hist || desk ? 'reload' : 'refresh');
  say('action', t(start ? 'preview' : 'apply'));
  $('action').disabled = start ? !source || !target : !chosen.size;
  for (const [id, p] of [
    ['src', source],
    ['dst', target],
  ]) {
    say(id, p || t('choose'));
    $(id).title = p;
  }
  const rule = $('rule').value,
    month = new Date().toLocaleDateString('sv-SE').slice(0, 7);
  say(
    'example',
    t('example') +
      '   ·   ' +
      (rule === 'month' ? '' : 'Documents/') +
      (rule === 'type' ? '' : month + '/') +
      'Report.pdf',
  );
  const custom=rule==='custom'
  $('customField').hidden=!custom
  if(custom)say('example',t('watchHint'))
  const mode=$('schedule').value
  $('pauseAuto').hidden=start||hist||mode==='off'
  say('pauseAuto',t(mode)+'  ·  '+t('pauseAuto'))
  if (desk) {
    $('pauseAuto').hidden=true;
    desktopPane.render();
    return;
  }
  if (start) return;
  label($('search'), ($('search').placeholder = t(hist ? 'searchHistory' : 'search')));
  $('paths').hidden = hist;
  $('tabs').hidden = hist;
  $('clear').hidden = hist;
  if (!hist) {
    say('paths', t('settings') + '    ·    ' + source + '    →    ' + target);
    $('paths').title = $('paths').textContent;
  }
  say('hint', t(hist ? 'historyHint' : view === 'duplicates' ? 'dupHint' : 'hint'));
  list();
}
function cell(row, txt, cls) {
  const td = el('td', txt, cls);
  if (txt) td.title = txt;
  row.append(td);
  return td;
}
function tick(txt) {
  const c = el('input');
  c.type = 'checkbox';
  label(c, txt);
  return c;
}
function list() {
  armPreview();
  const hist = view === 'history',
    dup = view === 'duplicates',
    q = $('search').value.trim().toLowerCase();
  const body = $('rows'),
    head = $('columns');
  body.closest('table').className = hist ? 'history' : '';
  body.replaceChildren();
  head.replaceChildren();
  for (const id of ['all', 'ready', 'conflicts']) {
    $(id).classList.toggle('active', tab === id);
    $(id).setAttribute('aria-pressed', String(tab === id));
  }
  if (hist) {
    for (const k of ['date', 'source', 'target', 'batch', 'result'])
      head.append(el('th', k === 'count' ? t('batch') : t(k)));
    for (const b of batches) {
      if (!(b.source + ' ' + b.target + ' ' + b.id).toLowerCase().includes(q)) continue;
      const tr = el('tr');
      cell(tr, b.id.replace(/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d).*$/, '$1-$2-$3 $4:$5'));
      cell(tr, b.source);
      cell(tr, b.target);
      cell(tr, t('count', { n: b.total }));
      if (b.left) {
        const btn = el('button', t('undo') + ' (' + b.left + ')', 'plain');
        btn.onclick = () =>
          run('waiting', async () => review(await invoke('details', { id: b.id }), b.id));
        cell(tr).append(btn);
      } else cell(tr, t('undone'), 'good');
      body.append(tr);
    }
    say('summary', t('undoable', { n: batches.reduce((n, b) => n + b.left, 0) }));
  } else {
    const shown = plan.rows
      .map((r, i) => ({ r, i }))
      .filter(
        ({ r }) =>
          (!group || group === r.group) &&
          (!dup || r.duplicate) &&
          (tab === 'all' || (tab === 'ready' ? ready(r) : r.conflict)) &&
          (r.from + ' ' + r.to).toLowerCase().includes(q),
      );
    if (dup) shown.sort((a, b) => a.r.digest.localeCompare(b.r.digest));
    const ids = shown.filter(({ r }) => ready(r)).map(({ i }) => i);
    const select = tick(t('select')),
      th = el('th', undefined, 'check');
    th.append(select);
    head.append(th);
    for (const k of ['from', 'to', 'size', 'status']) head.append(el('th', t(k)));
    function update() {
      armPreview();
      const n = ids.filter((i) => chosen.has(i)).length;
      select.disabled = !ids.length;
      select.indeterminate = n > 0 && n < ids.length;
      select.checked = n > 0 && n === ids.length;
      const total = Array.from(chosen).reduce((sum, i) => sum + plan.rows[i].size, 0);
      say(
        'summary',
        t('selected', { n: chosen.size, size: size(total) }) +
          '    ·    ' +
          t('skip', { n: plan.skipped }),
      );
      $('clear').disabled = $('action').disabled = !chosen.size;
    }
    select.onchange = () => {
      for (const i of ids) select.checked ? chosen.add(i) : chosen.delete(i);
      list();
      $('columns').querySelector('input').focus();
    };
    for (const { r, i } of shown) {
      const tr = el('tr'),
        c = tick(r.from);
      c.disabled = r.conflict;
      c.checked = chosen.has(i);
      tr.classList.toggle('pick', c.checked);
      c.onchange = () => {
        c.checked ? chosen.add(i) : chosen.delete(i);
        tr.classList.toggle('pick', c.checked);
        update();
      };
      cell(tr).append(c);
      const file = el('button', r.from);
      file.title = r.from;
      file.onclick = () =>
        dialog(t('from'), t(r.group) + ' · ' + size(r.size), [
          [path(source, r.from), path(target, r.to), 'SHA-256   ' + r.digest],
        ]);
      cell(tr).append(file);
      cell(tr, r.to);
      cell(tr, size(r.size));
      cell(
        tr,
        r.conflict
          ? t('conflict')
          : r.duplicate
            ? dup
              ? '#' + r.digest.slice(0, 8)
              : t('duplicate')
            : t('ready'),
        ready(r) ? 'good' : 'bad',
      );
      body.append(tr);
    }
    update();
  }
  $('empty').hidden = !!body.children.length;
  say(
    'none',
    t(
      hist && !batches.length
        ? 'noHistory'
        : dup && !plan.rows.some((r) => r.duplicate)
          ? 'noDups'
          : 'empty',
    ),
  );
  say('why', t(hist ? 'noPlan' : 'emptyHint'));
  say('total', t('count', { n: body.children.length }));
}
function dialog(title, warning, lines, confirm, fn) {
  say('question', title);
  say('warning', warning);
  $('files').replaceChildren();
  for (const [a, b, c] of lines) {
    const row = el('div');
    row.append(el('strong', a), el('p', b));
    if (c) row.append(el('p', c));
    $('files').append(row);
  }
  say('cancel', t(fn ? 'cancel' : 'close'));
  $('yes').hidden = !fn;
  say('yes', confirm || '');
  $('yes').onclick = () => {
    $('review').close();
    fn?.();
  };
  $('review').showModal();
  $('files').scrollTop = 0;
  $('cancel').focus();
}
function review(p, id) {
  const ids = [...chosen],
    rows = id ? p.rows : ids.map((i) => p.rows[i]);
  if (!rows.length) throw 'invalid';
  const lines = rows.map((r) => {
    const a = path(p.source, r.from),
      b = path(p.target, r.to);
    return id ? [b, '→ ' + a] : [a, '→ ' + b, r.duplicate ? t('duplicate') : ''];
  });
  dialog(
    t(id ? 'undoTitle' : 'moveTitle', { n: rows.length }),
    t(id ? 'undoHint' : 'moveHint'),
    lines,
    t(id ? 'undo' : 'apply'),
    () =>
      run(id ? 'reverting' : 'moving', async () => {
        discard();
        stopPreview();
        const report = await invoke(id ? 'undo' : 'apply', id ? { id } : { ids });
        let updated = false;
        try {
          batches = await invoke('history');
          focusView('history');
          updated = true;
        } catch {
          error = 'read';
        }
        dialog(
          t('result'),
          t('complete', { ok: report.moved, fail: report.errors.length }) +
            (report.stopped ? ' · ' + t('cancelled') : '') +
            (updated ? '' : ' · ' + t('runHint')),
          report.errors.map(([file, key]) => [file, t(key)]),
        );
      }),
  );
}
async function run(stage, fn) {
  if (busy) return;
  busy = true;
  error = '';
  $('notice').hidden = true;
  const controls = ['sidebar', 'setup', 'content', 'deskPanel', document.querySelector('header')];
  controls.forEach((k) => ((typeof k === 'string' ? $(k) : k).inert = true));
  $('progress').hidden = false;
  $('bar').removeAttribute('value');
  say('stage', t(stage));
  $('stop').hidden = stage === 'waiting';
  $('stop').disabled = false;
  let active = true;
  const timer = setInterval(async () => {
    try {
      const [i, n] = await invoke('progress');
      if (active && n) {
        $('bar').max = n;
        $('bar').value = i;
        if (!$('stop').disabled) say('stage', t(stage) + '  ' + i + ' / ' + n);
      }
    } catch {}
  }, 250);
  try {
    await fn();
  } catch (e) {
    error = typeof e === 'string' && Object.hasOwn(messages, e) ? e : 'failed';
  } finally {
    active = false;
    clearInterval(timer);
    busy = false;
    $('progress').hidden = true;
    controls.forEach((k) => ((typeof k === 'string' ? $(k) : k).inert = false));
    draw();
  }
}
function navigate(next, category) {
  error = '';
  if (next === 'desktop') {
    focusView(next);
    draw();
    return desktopPane.refresh();
  }
  if (next === 'history')
    return run('waiting', async () => {
      batches = await invoke('history');
      focusView(next);
    });
  focusView(next, category);
  draw();
}
let nextPreview = 0;
let previewTimer = null;
function clearPreviewTimer() {
  clearTimeout(previewTimer);
  previewTimer = null;
}
function stopPreview() {
  clearPreviewTimer();
  $('schedule').value = 'off';
  nextPreview = 0;
}
function previewReady() {
  return plan && ['watch', 'timer'].includes($('schedule').value) && !busy &&
    !chosen.size && view === 'organize' && tab === 'all' && !group &&
    !$('search').value && !document.querySelector('dialog[open]');
}
// Keep one deadline. State changes re-arm it without a background polling loop.
function armPreview() {
  clearPreviewTimer();
  if (previewReady()) {
    previewTimer = setTimeout(scheduledPreview, Math.max(0, nextPreview - Date.now()));
  }
}
$('pauseAuto').onclick = () => { stopPreview(); draw(); };
$('schedule').onchange = () => {
  nextPreview = Date.now() + ($('schedule').value === 'watch' ? 60000 : 300000);
  draw();
};
document.addEventListener('close', armPreview, true);
async function scheduledPreview() {
  clearPreviewTimer();
  if (!previewReady()) return;
  if (Date.now() < nextPreview) return armPreview();
  await scan(true);
}
function scan(auto = false) {
  return run('scanning', async () => {
    const mode = $('schedule').value;
    const rule = $('rule').value === 'custom' ? 'custom:' + $('mapping').value : $('rule').value;
    if (!auto) discard();
    try {
      // The result is already a complete snapshot. Avoid two full JSON copies.
      plan = await invoke('preview', { rule, recursive: $('recursive').checked });
      nextPreview = Date.now() + (mode === 'watch' ? 60000 : 300000);
    } catch (e) {
      stopPreview();
      discard();
      throw e;
    }
  });
}
for (const id of ['organize', 'history', 'duplicates', 'desktop']) $(id).onclick = () => navigate(id);
for (const id of ['all', 'ready', 'conflicts'])
  $(id).onclick = () => {
    tab = id;
    list();
  };
for (const id of ['source', 'target'])
  $(id).onclick = () =>
    run('waiting', async () => {
      const p = await invoke('pick', { input: id === 'source' });
      if (p) {
        discard();
        if (id === 'source') source = p;
        else target = p;
      }
    });
$('stop').onclick = async () => {
  $('stop').disabled = true;
  say('stage', t('stopping'));
  await invoke('cancel');
};
$('refresh').onclick = () => view==='desktop' ? desktopPane.refresh() : (view === 'history' ? navigate('history') : scan());
$('action').onclick = () => (setup() ? scan() : review(plan));
$('paths').onclick = () => {
  discard();
  draw();
};
$('rule').onchange = draw;
$('search').oninput = list;
$('clear').onclick = () => {
  chosen.clear();
  list();
};
$('cancel').onclick = () => $('review').close();
$('side').onclick = () => {
  $('sidebar').hidden = !$('sidebar').hidden;
  $('side').setAttribute('aria-expanded', String(!$('sidebar').hidden));
  label($('side'), t($('sidebar').hidden ? 'show' : 'hide'));
};
document.addEventListener('keydown', (e) => {
  if (busy || document.querySelector('dialog[open]') || !(e.ctrlKey || e.metaKey)) return;
  const key = e.key.toLowerCase();
  if (['b', 'f', 'r'].includes(key)) e.preventDefault();
  if (key === 'b') $('side').click();
  if (key === 'd' && e.shiftKey) {e.preventDefault();navigate('desktop');}
  if (key === 'f' && !setup()) $(view==='desktop'?'deskSearch':'search').focus();
  if (key === 'r' && !setup()) $('refresh').click();
});
document.querySelectorAll('[data-icon]').forEach((n) => icon(n, n.dataset.icon));
$('lang').onchange = () => {
  localStorage.setItem('locale', $('lang').value);
  translate();
};
$('lang').value = localStorage.getItem('locale') || 'auto';
translate();

;(()=>{
 if(!window.__TAURI__?.core?.invoke)return;
 const messages={
 label:['版本与更新','Version & updates'],current:['当前版本','Current version'],latest:['最新稳定版','Latest stable release'],check:['检查更新','Check for updates'],open:['下载并校验','Download & verify'],rollback:['回退上版','Restore previous'],close:['关闭','Close'],checking:['正在访问 GitHub…','Contacting GitHub…'],error:['无法检查或启动更新，请检查网络或访问发布页。','Unable to check or start the update. Check your connection or visit Releases.'],none:['已是最新版本','Up to date'],manual:['仅在点击检查时连接 GitHub。可复制下方地址查看完整安装包。','Only contacts GitHub on request. Copy the URL below for full packages.'],tip:['Windows 便携版只更换主程序，请先完成正在进行的任务。在新窗口中核对路径，退出本程序后输入 YES 确认。其他依赖变化请下载完整包。','The Windows portable updater replaces only the executable. Finish active tasks, check the path in the new window, quit the app and type YES. Use the full package for dependency changes.'],confirm:['继续打开版本管理窗口？','Open the version manager?'],started:['请在版本管理窗口继续。','Continue in the version manager window.']};
 const zh=()=>document.documentElement.lang.startsWith('zh');
 const vt=k=>messages[k][zh()?0:1];
 const make=(tag,txt)=>{let e=document.createElement(tag);e.textContent=txt||'';return e};
 const btn=(key,f)=>{let e=make('button',vt(key));e.type='button';e.onclick=f;return e};
 const invoke=window.__TAURI__.core.invoke;
 const entry=btn('label',open);
 entry.id='versionButton';
 const foot=document.querySelector('aside footer, aside .bottom');
 if(!foot)return;
 foot.append(entry);
 new MutationObserver(()=>entry.textContent=vt('label')).observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
 async function open(){
 const dlg=make('dialog');dlg.id='releaseWindow';dlg.setAttribute('aria-label',vt('label'));
 const text=make('p',vt('manual')),result=make('p'),actions=make('div'),close=btn('close',()=>dlg.close());
 result.setAttribute('role','status');dlg.append(make('h2',vt('label')),text,result,actions,close);document.body.append(dlg);dlg.onclose=()=>dlg.remove();dlg.showModal();
 try{
 const meta=await invoke('release_info',{check:false});
 const url=make('code','https://github.com/'+meta.repo+'/releases');
 text.before(make('p',vt('current')+'  '+meta.version));text.after(url);
 async function run(rollback,version){
 if(!confirm(vt('confirm')+'\n'+vt('tip')))return;
 try{await invoke('release_task',{rollback,zh:zh(),version});result.textContent=vt('started');actions.replaceChildren()}catch{result.textContent=vt('error')}
 }
 const check=btn('check',async()=>{
 result.textContent=vt('checking');check.disabled=true;
 try{
 let v=await invoke('release_info',{check:true});
 result.textContent=(v.newer?vt('latest'):vt('none'))+'  '+v.latest+(meta.windows&&v.bytes?' · '+(v.bytes/1048576).toFixed(1)+' MiB':'')+'\n'+v.notes;
 if(v.newer&&meta.windows&&v.bytes){actions.prepend(btn('open',()=>run(false,v.latest)));check.remove()}
 }catch{result.textContent=vt('error')}finally{check.disabled=false}
 });
 actions.append(check);
 if(meta.windows){result.before(make('p',vt('tip')));actions.append(btn('rollback',()=>run(true,'')))}
 }catch{result.textContent=vt('error')}
 }
})();
