'use strict';
const desktopPane = (() => {
  const types = ['apps', 'folders', 'documents', 'media', 'webLinks', 'otherFiles'];
  const storage = 'filesort.desktop.v1';
  const modal = $('deskDialog'),
    fields = $('deskFields'),
    buttons = $('deskButtons');
  const defaults = () => types.map((key) => ({ key, name: '', folded: false, ids: [] }));
  let groups = defaults(),
    items = [],
    loaded = false,
    revision = 0,
    skipped = 0,
    drag = null,
    flash = '',
    damaged = false;
  const title = (g) => g.name || t(g.key);
  const itemName = (i) => (i.kind === 'recycleBin' ? t('recycleBin') : i.name);
  const itemSource = (i) =>
    t(i.kind === 'recycleBin' ? 'systemItem' : i.external ? 'boxLocal' : i.public ? 'sharedDesktop' : 'mine');
  function parse(raw) {
    const data = JSON.parse(raw);
    if (data?.version !== 1 || !Array.isArray(data.groups) || data.groups.length > 106)
      throw 'deskInvalid';
    const names = new Set(),
      keys = new Set(),
      ids = new Set();
    const result = data.groups.map((g) => {
      if (
        !g ||
        typeof g.key !== 'string' ||
        keys.has(g.key) ||
        typeof g.name !== 'string' ||
        g.name.length > 40 ||
        /[\x00-\x1f\x7f]/.test(g.name) ||
        typeof g.folded !== 'boolean' ||
        !Array.isArray(g.ids)
      )
        throw 'deskInvalid';
      if (!types.includes(g.key) && (!/^custom[0-9]{1,18}$/.test(g.key) || !g.name.trim()))
        throw 'deskInvalid';
      if (g.name) {
        const name = g.name.trim().toLowerCase();
        if (
          !name ||
          names.has(name) ||
          types.some((k) => k !== g.key && messages[k].some((v) => v.toLowerCase() === name))
        )
          throw 'deskInvalid';
        names.add(name);
      }
      keys.add(g.key);
      for (const id of g.ids) {
        if (
          typeof id !== 'string' ||
          !/^[a-f0-9]{64}$/.test(id) ||
          ids.has(id) ||
          ids.size >= 15000
        )
          throw 'deskInvalid';
        ids.add(id);
      }
      return { key: g.key, name: g.name, folded: g.folded, ids: g.ids };
    });
    if (types.some((k) => !keys.has(k))) throw 'deskInvalid';
    return result;
  }
  const encode = () => JSON.stringify({ version: 1, groups });
  try {
    const raw = localStorage.getItem(storage);
    if (raw) groups = parse(raw);
  } catch {
    damaged = true;
  }
  function save(change, message = '') {
    const old = encode();
    try {
      change();
      const data = encode();
      parse(data);
      localStorage.setItem(storage, data);
      damaged = false;
      flash = message;
      if (window.boxHub?.enabled) {
        const current = new Set(groups.flatMap((g) => g.ids));
        const ids = JSON.parse(old)
          .groups.flatMap((g) => g.ids)
          .filter((id) => !current.has(id));
        if (ids.length)
          invoke('box_forget', { ids }).catch(() => {
            flash = 'write';
            status();
          });
      }
    } catch (e) {
      groups = parse(old);
      flash = e === 'deskInvalid' ? e : 'write';
    }
    render();
    return !flash || flash === message;
  }
  function partitions() {
    const map = new Map(groups.map((g) => [g.key, []]));
    const free = new Map(items.map((i) => [i.id, i]));
    for (const g of groups)
      for (const id of g.ids) {
        if (free.has(id)) {
          map.get(g.key).push(free.get(id));
          free.delete(id);
        }
      }
    // A system item only appears in a box the user has chosen. It never adds a layout group.
    for (const item of free.values()) {
      if (item.kind !== 'recycleBin') map.get(item.kind).push(item);
    }
    return map;
  }
  function rememberOrder(g, rows) {
    const live = new Set(items.map((i) => i.id));
    g.ids = rows.map((i) => i.id).concat(g.ids.filter((k) => !live.has(k)));
  }
  function move(id, key, before) {
    const item = items.find((i) => i.id === id),
      to = groups.find((g) => g.key === key);
    if (!item || !to || id === before) return;
    const rows = partitions()
      .get(key)
      .filter((i) => i.id !== id);
    const index = rows.findIndex((i) => i.id === before);
    rows.splice(index < 0 ? rows.length : index, 0, item);
    save(() => {
      for (const g of groups) g.ids = g.ids.filter((v) => v !== id);
      to.folded = false;
      rememberOrder(to, rows);
    });
    findTile(id)?.focus();
  }
  function findTile(id) {
    return $('deskScroll').querySelector('[data-id="' + id + '"] .deskLaunch');
  }
  function reorder(g, idx) {
    save(() => {
      groups.splice(groups.indexOf(g), 1);
      groups.splice(idx, 0, g);
    });
    $('deskScroll')
      .querySelector('[data-key="' + g.key + '"] .fold')
      ?.focus();
  }
  function btn(key, fn, cls = 'plain') {
    const b = el('button', t(key), cls);
    b.type = 'button';
    b.onclick = fn;
    b.dataset.do = key;
    return b;
  }
  function more(name, fn) {
    const b = icon(btn('deskOptions', fn, 'more'), 'more');
    label(b, t('deskOptions', { name }));
    return b;
  }
  function dialog(heading, ok, fn, note = '') {
    if (modal.open) modal.close();
    say('deskHeading', heading);
    say('deskAlert', '');
    fields.replaceChildren();
    if (note) fields.append(el('p', note));
    const cancel = btn(ok ? 'cancel' : 'close', () => modal.close());
    buttons.replaceChildren(cancel);
    if (ok) {
      const submit = btn(ok, null, 'primary');
      submit.type = 'submit';
      buttons.append(submit);
    }
    $('deskForm').onsubmit = (e) => {
      if (e.defaultPrevented) return;
      e.preventDefault();
      if (fn && fn() !== false && modal.open) modal.close();
    };
    modal.showModal();
    cancel.focus();
  }
  function inputLabel(key, input) {
    const l = el('label', t(key));
    l.htmlFor = input.id;
    fields.append(l, input);
  }
  function commandList() {
    const div = el('div', undefined, 'deskCommands');
    fields.append(div);
    return div;
  }
  function edit(g, createBox = false) {
    const pos = groups.indexOf(g),
      custom = g && !types.includes(g.key);
    const name = el('input');
    name.id = 'deskName';
    name.maxLength = 40;
    name.value = g ? title(g) : '';
    dialog(t(g ? 'groupEdit' : createBox ? 'boxCreate' : 'newGroup'), 'deskSave', () => {
      const value = name.value.trim();
      // A failed save can rebuild the list. Resolve the current group before every retry.
      // 保存失败可能重建列表，重试前重新定位分组。
      if (g) {
        const current = groups.find((row) => row.key === g.key);
        if (!current) {
          say('deskAlert', t('deskChanged'));
          name.focus();
          return false;
        }
        g = current;
      }
      if (
        !value ||
        types.some(
          (k) => k !== g?.key && messages[k].some((v) => v.toLowerCase() === value.toLowerCase()),
        ) ||
        groups.some((other) => other !== g && title(other).toLowerCase() === value.toLowerCase()) ||
        (!g && groups.length >= 106)
      ) {
        say('deskAlert', t('deskGroupInvalid'));
        name.focus();
        return false;
      }
      const ok = save(() => {
        if (g) g.name = types.includes(g.key) && value === t(g.key) ? '' : value;
        else groups.unshift({ key: 'custom' + Date.now(), name: value, folded: false, ids: [] });
      });
      if (!ok) {
        say('deskAlert', t(flash));
        name.focus();
        return false;
      }
      if (g) {
        // Rendering replaces the original menu button. Restore focus by stable ID.
        // 列表重绘后原按钮已失效，按分组标识恢复焦点。
        modal.close();
        const menu = $('deskScroll').querySelector('[data-key="' + g.key + '"] .deskHead .more');
        (menu || $('deskSearch')).focus({ preventScroll: true });
        return;
      }
      if (createBox) window.boxHub.show(groups[0].key);
      $('deskSearch').value = '';
      $('deskScope').value = 'all';
      $('deskScroll').scrollTop = 0;
      render();
    });
    inputLabel('groupName', name);
    if (g) {
      const list = commandList();
      for (const [key, d] of [
        ['deskEarlier', -1],
        ['deskLater', 1],
      ]) {
        const b = btn(key, () => {
          modal.close();
          reorder(g, pos + d);
        });
        b.disabled = !groups[pos + d];
        list.append(b);
      }
      list.append(
        btn('deskSort', () => {
          modal.close();
          save(() =>
            rememberOrder(
              g,
              partitions()
                .get(g.key)
                .sort((a, b) => itemName(a).localeCompare(itemName(b))),
            ),
          );
        }),
      );
      if (custom && window.boxHub?.enabled) {
        const visible = window.boxHub.has(g.key);
        list.append(
          btn(visible ? 'boxStop' : 'boxShow', () => {
            modal.close();
            window.boxHub.toggle(g.key);
          }),
        );
      }
      if (custom)
        list.append(
          btn(
            'deskDelete',
            () => {
              dialog(
                t('deskDelete'),
                'deskDelete',
                () => save(() => groups.splice(pos, 1)),
                t('deskDeleteHint'),
              );
            },
            'plain danger',
          ),
        );
    }
    name.focus();
    name.select();
  }
  async function launch(i, reveal = false) {
    if (modal.open) modal.close();
    if (!reveal && i.state === 'broken') {
      flash = 'broken';
      render();
      return;
    }
    try {
      await invoke('desktop_open', { id: i.id, stamp: i.stamp, reveal });
      flash = '';
      if (view === 'desktop') status();
    } catch (e) {
      flash = Object.hasOwn(messages, e) ? e : 'deskOpenError';
      if (view === 'desktop') status();
    }
  }
  function options(i, g) {
    const rows = partitions().get(g.key),
      at = rows.indexOf(i);
    const select = el('select');
    select.id = 'deskDestination';
    groups
      .filter((g) => !window.boxHub?.enabled || g.key.startsWith('custom'))
      .forEach((target) => select.add(new Option(title(target), target.key)));
    select.value = g.key;
    dialog(
      itemName(i),
      'deskSave',
      () => {
        if (select.value !== g.key) move(i.id, select.value);
      },
      itemSource(i) +
        (i.kind === 'recycleBin' ? '' : ' · ' + t(i.kind)) +
        (i.state === 'available' ? '' : ' · ' + t(i.state)),
    );
    inputLabel('deskGroup', select);
    const list = commandList();
    for (const [key, d] of [
      ['deskEarlier', -1],
      ['deskLater', 1],
    ]) {
      const b = btn(key, () => {
        modal.close();
        move(i.id, g.key, rows[at + (d === 1 ? 2 : -1)]?.id);
      });
      b.disabled = !rows[at + d];
      list.append(b);
    }
    if (window.boxHub?.enabled)
      list.append(
        btn('boxRemove', () => {
          modal.close();
          transfer([i.id], null);
        }),
      );
    const open = btn('deskOpen', () => launch(i));
    open.disabled = i.state === 'broken';
    list.append(open);
    if (i.kind !== 'recycleBin') list.append(btn('deskReveal', () => launch(i, true)));
  }
  async function fileLayout(restore) {
    modal.close();
    await run('waiting', async () => {
      const text = await invoke('desktop_layout', { data: restore ? null : encode() });
      if (text === null) return;
      if (!restore) {
        flash = 'deskSaved';
        return;
      }
      let next;
      try {
        next = parse(text);
      } catch {
        throw 'deskInvalid';
      }
      dialog(
        t('deskRestore'),
        'deskRestore',
        () =>
          save(() => {
            groups = next;
          }, 'deskRestored'),
        t('deskRestoreHint', { n: next.length }),
      );
    });
  }
  function layouts() {
    dialog(t('deskLayout'), null, null, t('deskLayoutHint'));
    const list = commandList();
    list.append(
      btn('deskExport', () => fileLayout(false)),
      btn('deskRestore', () => fileLayout(true)),
      btn(
        'deskReset',
        () =>
          dialog(
            t('deskReset'),
            'deskReset',
            () =>
              save(() => {
                groups = defaults();
              }),
            t(window.boxHub?.enabled ? 'boxResetHint' : 'deskResetHint'),
          ),
        'plain danger',
      ),
    );
    fields.append(el('p', t('deskShortcut')));
  }
  function draggable(node, source) {
    node.draggable = true;
    node.ondragstart = (e) => {
      e.stopPropagation();
      drag = source;
      e.dataTransfer.setData('text/plain', 'FileSort');
      e.dataTransfer.effectAllowed = 'move';
    };
    node.ondragend = () => {
      drag = null;
      document.querySelectorAll('.dropHere').forEach((n) => n.classList.remove('dropHere'));
    };
  }
  function drop(node, g, id) {
    node.ondragover = (e) => {
      if (!drag || (id && drag.group)) return;
      e.stopPropagation();
      e.preventDefault();
      node.classList.add('dropHere');
    };
    node.ondragleave = (e) => {
      if (!node.contains(e.relatedTarget)) node.classList.remove('dropHere');
    };
    node.ondrop = (e) => {
      if (!drag || (id && drag.group)) return;
      e.preventDefault();
      e.stopPropagation();
      node.classList.remove('dropHere');
      if (drag.group) reorder(drag.group, groups.indexOf(g));
      else move(drag.id, g.key, id);
      drag = null;
    };
  }
  function tile(i, g) {
    const box = el('div', undefined, 'deskTile');
    box.dataset.id = i.id;
    draggable(box, { id: i.id });
    drop(box, g, i.id);
    const b = btn('deskOpen', () => launch(i), 'deskLaunch');
    const app = i.kind === 'apps',
      short = app ? i.name.replace(/\.lnk$/i, '') : itemName(i);
    const mark = el('span', undefined, 'deskMark');
    const glyph = {
      recycleBin: 'recycleBin',
      folders: 'folder',
      documents: 'doc',
      webLinks: 'globe',
      media: 'picture',
      otherFiles: 'box',
    };
    if (app) mark.textContent = Array.from(short)[0]?.toUpperCase() || '↗';
    else icon(mark, glyph[i.kind]);
    mark.classList.add(app ? 'tone' + (parseInt(i.id.slice(0, 4), 16) % 6) : i.kind);
    mark.setAttribute('aria-hidden', 'true');
    const text = el('span', undefined, 'deskLabel');
    const sub = itemSource(i) + (i.state !== 'available' ? ' · ' + t(i.state) : '');
    text.append(el('strong', short), el('small', i.state === 'available' ? sub : t(i.state)));
    b.replaceChildren(mark, text);
    label(b, t('deskOpen') + ' · ' + itemName(i) + ' · ' + sub);
    if (i.state === 'broken') {
      box.classList.add('broken');
      label(b, t('deskOptions', { name: itemName(i) }) + ' · ' + sub);
      b.onclick = () => options(i, g);
    }
    b.onkeydown = (e) => {
      if (e.altKey && ['ArrowUp', 'ArrowDown'].includes(e.key)) {
        e.preventDefault();
        const list = partitions().get(g.key);
        const n = list.indexOf(i);
        if (e.key === 'ArrowUp' && n > 0) move(i.id, g.key, list[n - 1].id);
        if (e.key === 'ArrowDown' && n < list.length - 1) move(i.id, g.key, list[n + 2]?.id);
      }
    };
    box.append(
      b,
      more(itemName(i), () => options(i, g)),
    );
    return box;
  }
  function status() {
    const live = new Set(items.map((i) => i.id));
    const missing = groups.reduce((n, g) => n + g.ids.filter((k) => !live.has(k)).length, 0);
    const info = [
      flash ? t(flash) : '',
      damaged ? t('deskInvalid') : '',
      skipped ? t('deskSkipped', { n: skipped }) : '',
      missing && loaded ? t('deskStale', { n: missing }) : '',
    ].filter(Boolean);
    $('deskStatus').hidden = !info.length;
    say('deskStatus', info.join('  ·  '));
  }
  function render() {
    label($('deskSearch'), ($('deskSearch').placeholder = t('deskSearch')));
    label($('deskScope'), t('deskScope'));
    label($('desktop'), t('desktop') + ' · Ctrl/⌘ + Shift + D');
    status();
    const boxes = window.boxHub?.enabled;
    $('deskScope').hidden = !!boxes;
    $('layoutMenu').hidden = !!boxes;
    if (boxes) {
      label($('deskSearch'), ($('deskSearch').placeholder = t('boxSearch')));
      $('newGroup').querySelector('span').textContent = t('boxCreate');
      $('boxMenu').querySelector('span').textContent = t('boxPanel');
      $('deskFoot').firstElementChild.textContent = t('boxPanelTip');
    }
    const q = $('deskSearch').value.trim().toLowerCase(),
      scope = $('deskScope').value;
    const root = $('deskScroll'),
      byGroup = partitions(),
      fragment = document.createDocumentFragment();
    let shown = 0;
    for (const g of groups) {
      if (boxes && types.includes(g.key)) continue;
      const all = byGroup.get(g.key);
      const list = all.filter(
        (i) =>
          (!q || (itemName(i) + ' ' + title(g)).toLowerCase().includes(q)) &&
          (scope === 'all' ||
            (scope === 'broken' ? i.state === 'broken' : i.public === (scope === 'public'))),
      );
      if (!list.length && (types.includes(g.key) || q || scope !== 'all')) continue;
      shown += list.length;
      const section = el('section', undefined, 'deskGroup');
      section.dataset.key = g.key;
      const heading = el('div', undefined, 'deskHead');
      draggable(heading, { group: g });
      drop(section, g);
      const fold = btn(
        'deskGroup',
        () => {
          save(() => {
            g.folded = !g.folded;
          });
          root.querySelector('[data-key="' + g.key + '"] .fold')?.focus();
        },
        'fold',
      );
      const folded = g.folded && !q && scope === 'all';
      fold.disabled = !!q || scope !== 'all';
      fold.setAttribute('aria-expanded', String(!folded));
      fold.replaceChildren(
        icon(el('i'), folded ? 'right' : 'down'),
        el('strong', title(g)),
        el('small', String(list.length)),
      );
      heading.append(
        fold,
        more(title(g), () => edit(g)),
      );
      if (boxes) {
        const open = btn('boxOpen', () => window.boxHub.show(g.key));
        heading.insertBefore(open, heading.lastElementChild);
      }
      section.append(heading);
      if (!folded) {
        const grid = el('div', undefined, 'deskGrid');
        if (!list.length) grid.append(el('span', t('deskDrop'), 'dropHint'));
        else grid.append(...list.map((i) => tile(i, g)));
        section.append(grid);
      }
      fragment.append(section);
    }
    if (!fragment.childElementCount)
      fragment.append(
        el(
          'p',
          t(
            !loaded
              ? 'deskLoading'
              : boxes && !q
                ? 'boxNothing'
                : items.length
                  ? 'deskNone'
                  : 'deskEmpty',
          ),
          'deskBlank',
        ),
      );
    root.replaceChildren(fragment);
    window.boxHub?.sync();
    if (boxes) {
      const n = snapshot().length;
      say('deskCount', n || '');
      say('deskTotal', t('boxTotal', { n, m: shown }));
      return;
    }
    say('deskCount', loaded ? items.length : '');
    say('deskTotal', t('deskSummary', { shown, total: items.length }));
  }
  async function refresh() {
    await run('waiting', async () => {
      flash = '';
      // A transient Shell error must not replace a valid inventory with
      // an empty one. run() reports the error and redraws the previous view.
      try {
        const result = await invoke('desktop_list');
        items = result.items;
        revision++;
        skipped = result.skipped;
      } finally {
        loaded = true;
      }
    });
  }
  $('deskSearch').oninput = render;
  $('deskScope').onchange = render;
  $('layoutMenu').onclick = layouts;
  $('newGroup').onclick = () => (window.boxHub?.enabled ? window.createFileSortBox() : edit(null));
  function emptyBox() {
    let n = 1;
    while (groups.some((g) => title(g) === t('boxDefaultName') + ' ' + n)) n++;
    const key = 'custom' + Date.now();
    if (
      groups.length >= 106 ||
      !save(() =>
        groups.unshift({ key, name: t('boxDefaultName') + ' ' + n, ids: [], folded: false }),
      )
    )
      return null;
    $('deskSearch').value = '';
    render();
    return key;
  }
  function rename(key, name) {
    name = name?.trim();
    const g = groups.find((g) => g.key === key && key.startsWith('custom'));
    if (
      !g ||
      !name ||
      name.length > 40 ||
      groups.some((h) => h !== g && title(h).toLowerCase() === name.toLowerCase())
    )
      return false;
    return save(() => {
      g.name = name;
    });
  }
  function snapshot() {
    const live = new Set(items.map((i) => i.id));
    return groups
      .filter((g) => g.key.startsWith('custom'))
      .map((g) => ({
        key: g.key,
        name: g.name,
        ids: g.ids.filter((id) => live.has(id)),
      }));
  }
  function transfer(ids, key, before) {
    const group = groups.find((g) => g.key === key);
    const live = new Set(items.map((i) => i.id));
    const moving = new Set(ids.filter((id) => live.has(id)));
    if (!moving.size || (key && !group) || moving.has(before)) return false;
    return save(() => {
      for (const g of groups) g.ids = g.ids.filter((id) => !moving.has(id));
      if (group) {
        const index = group.ids.indexOf(before);
        group.ids.splice(index < 0 ? group.ids.length : index, 0, ...moving);
        group.folded = false;
      }
    });
  }
  return {
    render,
    refresh,
    emptyBox,
    rename,
    layouts,
    snapshot,
    transfer,
    inventory: () => items,
    get revision() {
      return revision;
    },
    dialog,
    btn,
    edit,
    notify: (key) => {
      flash = key;
      status();
    },
  };
})();
try {
  if (localStorage.getItem('desk.start') === 'true') navigate('desktop');
} catch {}
