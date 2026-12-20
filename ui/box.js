'use strict';
(async () => {
  const $ = (id) => document.getElementById(id),
    hub = new BroadcastChannel('filesort-boxes');
  const invoke = (cmd, data) => window.__TAURI__.core.invoke(cmd, data);
  const action = (action) => invoke('box_action', { action });
  let lang = (localStorage.getItem('locale') || navigator.language).startsWith('zh') ? 0 : 1;
  const t = (k) => (messages[k] || messages.boxError)[lang];
  const key = await action('id');
  const send = (action, data = {}) => hub.postMessage({ action, key, ...data });
  const panel = $('panel'),
    opts = $('options'),
    grid = $('grid'),
    cache = new Map(),
    pendingIcons = new Map();
  let rows = [],
    choices = [],
    binOwner,
    revision,
    timer,
    targetWarning,
    storageTimer,
    loaded = false,
    drag = null,
    suppress = false;
  function note(k, n = 0, target) {
    targetWarning = target;
    $('toast').textContent = t(k).replace('{n}', n);
    $('toast').hidden = false;
    clearTimeout(timer);
    timer = setTimeout(() => {
      targetWarning = undefined;
      $('toast').hidden = true;
    }, 4500);
  }
  function label(n, s) {
    n.title = s;
    n.setAttribute('aria-label', s);
  }
  function command(name, fn) {
    const b = document.createElement('button');
    b.textContent = name;
    b.onclick = () => {
      panel.close();
      fn();
    };
    opts.append(b);
    return b;
  }
  const tintKey = 'boxTint.' + key;
  const defaultTint = 58;
  function tint(value) {
    const pct =
      value !== null && Number.isFinite(+value)
        ? Math.max(0, Math.min(90, Math.round(+value)))
        : defaultTint;
    document.documentElement.style.setProperty('--alpha', ((100 - pct) / 100).toFixed(2));
    return pct;
  }
  tint(localStorage.getItem(tintKey) ?? localStorage.getItem('boxDefaultTint'));
  addEventListener('storage', (e) => {
    if (e.key === tintKey) tint(e.newValue);
  });
  function transparency() {
    menu(() => {
      panel.classList.add('tint');
      const slider = document.createElement('input'),
        hint = document.createElement('label'),
        pct = document.createElement('output');
      slider.id = 'tint';
      slider.type = 'range';
      slider.min = '0';
      slider.max = '90';
      slider.step = '1';
      hint.htmlFor = slider.id;
      hint.append(t('boxTint'), pct);
      opts.append(hint, slider);
      const preview = (v) => {
        const n = tint(v);
        slider.value = String(n);
        pct.textContent = n + '%';
        slider.setAttribute('aria-valuetext', pct.textContent);
      };
      preview(localStorage.getItem(tintKey) ?? localStorage.getItem('boxDefaultTint'));
      const change = (v) => {
        preview(v);
        try {
          localStorage.setItem(tintKey, slider.value);
        } catch {
          note('write');
        }
      };
      slider.oninput = () => change(slider.value);
      command(t('boxTintAll'), () => {
        try {
          for (const g of choices) localStorage.setItem('boxTint.' + g.key, slider.value);
          localStorage.setItem('boxDefaultTint', slider.value);
        } catch {
          note('write');
        }
      });
      command(t('boxResetTint'), () => change(defaultTint));
    });
    $('tint').focus();
  }
  function menu(build) {
    panel.classList.remove('tint');
    opts.replaceChildren();
    build();
    if (!panel.open) panel.showModal();
    panel.scrollTop = 0;
    opts.firstElementChild?.focus();
  }
  function main(newBox = false) {
    if (newBox) {
      send('new');
      return;
    }
    action('main')
      .then(() => send(newBox ? 'new' : 'main'))
      .catch(() => note('boxError'));
  }
  function more() {
    menu(() => {
      command(t('boxTint'), transparency);
      command(t('boxRename'), rename);
      command(t('boxAdd'), browse);
      const moveBin = binOwner && binOwner !== key;
      command(t(moveBin ? 'boxMoveBin' : 'boxAddBin'), () => send('addRecycleBin')).disabled =
        binOwner === key;
      command(t('boxCreate'), () => main(true));
      command(t('boxReload'), () => send('refresh'));
      command(t('boxMain'), () => main());
      command(t('boxStop'), () => send('stop'));
      command(t('boxQuit'), () =>
        menu(() => {
          const p = document.createElement('p');
          p.textContent = t('boxExitHint');
          opts.append(p);
          command(t('boxQuit'), () => send('quit'));
        }),
      );
    });
  }
  function transfer(i, dest, before) {
    send('transfer', { ids: [i.id], dest, before });
  }
  async function browse() {
    try {
      const ids = await invoke('box_browse');
      if (ids.length) send('drop', { ids });
    } catch (e) {
      note(Object.hasOwn(messages, e) ? e : 'boxOnly');
    }
  }
  function rename() {
    const input = document.createElement('input');
    input.value = $('name').textContent;
    input.maxLength = 40;
    label(input, t('boxRename'));
    const save = () => send('rename', { name: input.value });
    menu(() => {
      opts.append(input);
      const button = command(t('deskSave'), save);
      input.onkeydown = (e) => {
        if (e.key !== 'Enter' || textKeys.skip(e) || !panel.open || !input.isConnected) return;
        e.preventDefault();
        button.click();
      };
    });
    input.select();
  }
  async function open(i, reveal = false) {
    if (!reveal && i.state !== 'available') {
      note(i.state === 'broken' ? 'broken' : 'boxNoLaunch', 0, i);
      return;
    }
    try {
      await invoke('desktop_open', { id: i.id, stamp: i.stamp, reveal });
    } catch (e) {
      note(Object.hasOwn(messages, e) ? e : 'deskOpenError');
    }
  }
  function tools(i) {
    menu(() => {
      command(t('deskOpen'), () => open(i));
      if (i.kind !== 'recycleBin') command(t('deskReveal'), () => open(i, true));
      for (const g of choices.filter((g) => g.key !== key))
        command(t('boxMove') + ' · ' + g.name, () => transfer(i, g.key));
      command(t('boxRemove'), () => transfer(i, null));
    });
  }
  function bytesToBase64(bytes) {
    // Avoid Array.from(...).join(''), which creates one short-lived JS string
    // per byte and doubles the peak allocation while a batch of icons loads.
    let binary = '';
    for (let offset = 0; offset < bytes.length; offset += 8192) {
      binary += String.fromCharCode(...bytes.subarray(offset, offset + 8192));
    }
    return btoa(binary);
  }
  function setIcon(b, url) {
    const img = document.createElement('img');
    img.alt = '';
    img.draggable = false;
    img.src = url;
    b.firstElementChild.replaceWith(img);
  }
  // A slot belongs to a particular membership and stamp. Moving an item out
  // and back in must not let an old Shell reply populate the new slot.
  function releaseIcons(refreshBin, candidates = rows) {
    const live = new Map(candidates.filter((i) => i.state === 'available').map((i) => [i.id, i]));
    for (const map of [cache, pendingIcons]) {
      for (const [id, slot] of map) {
        const item = live.get(id);
        if (!item || item.stamp !== slot.stamp || (refreshBin && item.kind === 'recycleBin')) {
          map.delete(id);
          if (map === cache) {
            const b = grid.querySelector('[data-id="' + id + '"]');
            if (b && b.firstElementChild !== b.lastElementChild) {
              const mark = document.createElement('i');
              mark.textContent = Array.from(b.lastElementChild.textContent)[0]?.toUpperCase() || '•';
              b.firstElementChild.replaceWith(mark);
            }
          }
        }
      }
    }
  }
  // Small boxes use one batch. For long boxes, binary-search the natural grid
  // rows and retain one nearby row above and below the viewport for scrolling.
  function iconRows() {
    if (grid.hidden) return [];
    if (rows.length <= 64) return rows;
    const bounds = grid.getBoundingClientRect();
    if (!bounds.height) return [];
    function boundary(past) {
      let lo = 0, hi = rows.length;
      while (lo < hi) {
        const mid = (lo + hi) >>> 1;
        if (past(grid.children[mid].getBoundingClientRect())) hi = mid;
        else lo = mid + 1;
      }
      return lo;
    }
    return rows.slice(
      boundary((r) => r.bottom > bounds.top - 96),
      boundary((r) => r.top >= bounds.bottom + 96),
    );
  }
  let iconPass = 0, scrollTimer;
  function viewportChanged() {
    if (rows.length <= 64 || grid.hidden || scrollTimer) return;
    scrollTimer = setTimeout(() => {
      scrollTimer = undefined;
      if (rows.length > 64 && !grid.hidden) icons();
    }, 32);
  }
  grid.addEventListener('scroll', viewportChanged, { passive: true });
  if (window.ResizeObserver) new ResizeObserver(viewportChanged).observe(grid);
  async function icons() {
    const pass = ++iconPass;
    const visible = iconRows();
    if (visible !== rows) releaseIcons(false, visible);
    const todo = visible.filter((i) =>
      i.state === 'available' && !cache.has(i.id) && !pendingIcons.has(i.id));
    for (let start = 0; start < todo.length; start += 64) {
      const batch = todo.slice(start, start + 64);
      if (pass !== iconPass) return;
      const requests = new Map();
      for (const i of batch) {
        if (cache.has(i.id) || pendingIcons.has(i.id)) continue;
        const slot = { stamp: i.stamp };
        pendingIcons.set(i.id, slot);
        requests.set(i.id, slot);
      }
      if (!requests.size) continue;
      try {
        const files = await invoke('box_icons', {
          ids: [...requests.keys()],
          stamps: Array.from(requests.values(), (slot) => slot.stamp),
        });
        for (const [id, data] of files) {
          const slot = requests.get(id);
          if (!slot || pendingIcons.get(id) !== slot) continue;
          const b = grid.querySelector('[data-id="' + id + '"]');
          if (!b || b.dataset.stamp !== slot.stamp) continue;
          const url = 'data:image/png;base64,' + bytesToBase64(new Uint8Array(data));
          cache.set(id, { stamp: slot.stamp, url });
          setIcon(b, url);
        }
      } catch {} // Keep initials when the shell has no icon.
      finally {
        for (const [id, slot] of requests) {
          if (pendingIcons.get(id) === slot) pendingIcons.delete(id);
        }
      }
    }
  }
  function tile(i) {
    const b = document.createElement('button'),
      mark = document.createElement('i'),
      name = document.createElement('span');
    const bin = i.kind === 'recycleBin';
    const title = bin ? t('recycleBin') : i.name;
    const display = title.replace(/\.lnk$/i, '');
    name.textContent = display;
    mark.textContent = i.state === 'broken' ? '!' : Array.from(display)[0]?.toUpperCase() || '•';
    b.append(mark, name);
    b.dataset.id = i.id;
    b.dataset.stamp = i.stamp;
    b.className = i.state;
    label(
      b,
      title +
        ' · ' +
        t(bin ? 'systemItem' : i.external ? 'boxLocal' : i.public ? 'sharedDesktop' : 'mine') +
        (i.state === 'available' ? '' : ' · ' + t(i.state)),
    );
    if (cache.has(i.id)) setIcon(b, cache.get(i.id).url);
    b.ondblclick = () => {
      if (!suppress) open(i);
    };
    // WebView2 can consume a physical right-button press without dispatching
    // contextmenu on a transparent, always-on-bottom window. Handle both
    // phases so the item menu is always reachable. Once the dialog is open,
    // the later contextmenu phase must not create a second dialog.
    const showContext = (e) => {
      e.preventDefault();
      e.stopPropagation();
      hub.postMessage({ type: 'close-context', key });
      if (panel.open) return;
      tools(i);
    };
    b.oncontextmenu = (e) => showContext(e);
    b.onkeydown = (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        open(i);
      }
      if (e.key === ' ' || e.key === 'F2') {
        e.preventDefault();
        tools(i);
      }
      if (!e.altKey || !['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
      e.preventDefault();
      const n = rows.findIndex((row) => row.id === i.id);
      if (n < 0) return;
      if (e.key === 'ArrowLeft' && n > 0) transfer(i, key, rows[n - 1].id);
      if (e.key === 'ArrowRight' && n < rows.length - 1) transfer(i, key, rows[n + 2]?.id);
    };
    function clear(d) {
      if (drag !== d) return;
      drag = null;
      document.removeEventListener('keydown', d.escape, true);
      b.classList.remove('dragging');
      if (suppress) $('toast').hidden = true;
      if (b.hasPointerCapture(d.id)) b.releasePointerCapture(d.id);
    }
    function commit(dest, before) {
      if (!b.isConnected) return;
      if (dest === 'desktop') transfer(i, null);
      else if (dest && dest !== key) transfer(i, dest);
      else if (dest === key) {
        if (before !== i.id) transfer(i, key, before);
      } else note('boxDragCancel');
    }
    async function watch(d) {
      const release = await invoke('box_drag_watch').catch(() => null);
      if (d !== drag) return;
      d.watching = false;
      if (release?.cancel || (!release && d.lost)) {
        clear(d);
        return;
      }
      if (!release) return;
      // Give pointerup priority for precise ordering in the source box.
      // A stale watcher must never commit a later gesture.
      d.released = true;
      setTimeout(() => {
        if (d !== drag) return;
        clear(d);
        if (release.dest === key || !(suppress || release.moved)) return;
        suppress = true;
        commit(release.dest);
      }, 60);
    }
    b.onpointerdown = (e) => {
      if (e.button === 2) {
        showContext(e);
        return;
      }
      if (e.button !== 0 || e.isPrimary === false) return;
      drag?.cancel();
      suppress = false;
      const d = {
        x: e.clientX,
        y: e.clientY,
        id: e.pointerId,
        owner: b,
        cancel: () => clear(d),
        escape: (ev) => {
          if (ev.key === 'Escape') {
            ev.preventDefault();
            clear(d);
          }
        },
        watching: e.pointerType === 'mouse',
      };
      drag = d;
      document.addEventListener('keydown', d.escape, true);
      if (d.watching) watch(d);
      try {
        b.setPointerCapture(e.pointerId);
      } catch {
        b.onlostpointercapture(e);
      }
    };
    b.onpointermove = (e) => {
      if (drag?.owner !== b || drag.id !== e.pointerId || suppress) return;
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) {
        suppress = true;
        note(bin ? 'boxDragBin' : i.external ? 'boxDragLocal' : 'boxDragOut');
        b.classList.add('dragging');
      }
    };
    b.onpointercancel = () => {
      if (drag?.owner === b) clear(drag);
    };
    b.onlostpointercapture = (e) => {
      if (drag?.owner !== b || drag.id !== e.pointerId) return;
      drag.lost = true;
      if (!drag.watching && !drag.released) clear(drag);
    };
    b.ondragstart = (e) => e.preventDefault();
    b.onpointerup = async (e) => {
      if (drag?.owner !== b || drag.id !== e.pointerId) return;
      const d = drag;
      const moved = suppress || Math.hypot(e.clientX - d.x, e.clientY - d.y) > 6;
      clear(d);
      if (!moved) return;
      suppress = true;
      const before = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-id]')
        ?.dataset.id;
      try {
        commit(await action('target'), before);
      } catch {
        note('boxError');
      }
    };
    return b;
  }
  function sameRow(a, b) {
    return a.id === b.id && a.stamp === b.stamp && a.state === b.state &&
      a.name === b.name && a.kind === b.kind && a.public === b.public &&
      a.external === b.external;
  }
  // Keep unchanged buttons connected. Recreating or moving the active button
  // can release native pointer capture before the Windows drag watcher returns.
  function reconcile(previous, sameLanguage) {
    const selected = document.activeElement;
    const selectedId = selected?.dataset?.id;
    if (!rows.length || !previous.length || !sameLanguage) {
      drag?.cancel();
      grid.replaceChildren(...rows.map(tile));
      if (!rows.length) {
        const hint = document.createElement('p');
        hint.textContent = t('boxEmpty');
        grid.append(hint);
      }
    } else {
      const reusable = new Map(previous.map((row, n) => [row.id, { row, node: grid.children[n] }]));
      const nodes = rows.map((row) => {
        const old = reusable.get(row.id);
        if (!old || !sameRow(row, old.row)) return tile(row);
        reusable.delete(row.id);
        return old.node;
      });
      for (const { node } of reusable.values()) {
        if (drag?.owner === node) drag.cancel();
        node.remove();
      }
      // Place siblings on either side of one stationary drag or focus target.
      const pinned = nodes.indexOf(drag?.owner ?? selected);
      for (let i = pinned - 1; i >= 0; --i) {
        if (nodes[i].nextElementSibling !== nodes[i + 1])
          grid.insertBefore(nodes[i], nodes[i + 1]);
      }
      for (let i = pinned + 1; i < nodes.length; ++i) {
        const current = i ? nodes[i - 1].nextElementSibling : grid.firstElementChild;
        if (current !== nodes[i]) grid.insertBefore(nodes[i], current);
      }
    }
    if (selectedId && document.activeElement !== selected)
      grid.querySelector('[data-id="' + selectedId + '"]')?.focus();
  }
  function render(data) {
    const refreshed = revision !== data.revision;
    const previous = rows;
    const sameLanguage = loaded && lang === data.lang;
    const keepNodes = sameLanguage && rows.length === data.rows.length &&
      rows.every((r, i) => sameRow(r, data.rows[i]) && !(refreshed && r.kind === 'recycleBin'));
    if (targetWarning && !data.rows.some((row) => sameRow(targetWarning, row))) {
      clearTimeout(timer);
      targetWarning = undefined;
      $('toast').hidden = true;
    }
    loaded = true;
    lang = data.lang;
    choices = data.choices;
    binOwner = data.binOwner;
    if (keepNodes) {
      // A sibling changed. Do not interrupt pointer capture, keyboard focus or
      // a pending icon batch. Still refresh menu destinations and the title.
      if ($('name').textContent !== data.group.name)
        document.title = $('name').textContent = data.group.name;
      revision = data.revision;
      if (refreshed && !pendingIcons.size) icons();
      return;
    }
    rows = data.rows;
    // The shell can change the full/empty icon without changing the item's ID or stamp.
    releaseIcons(revision !== data.revision);
    revision = data.revision;
    document.documentElement.lang = lang ? 'en' : 'zh-CN';
    document.title = $('name').textContent = data.group.name;
    $('name').title = t('boxHint');
    label($('menu'), t('boxManage'));
    label($('add'), t('boxAdd'));
    $('close').textContent = t('close');
    folded(localStorage.getItem('boxFold.' + key) === 'true');
    reconcile(previous, sameLanguage);
    icons();
    window.rememberBox();
  }
  function folded(f) {
    $('fold').setAttribute('aria-expanded', String(!f));
    $('fold').textContent = f ? '›' : '⌄';
    label($('fold'), t(f ? 'boxExpand' : 'boxFold'));
    grid.hidden = f;
  }
  $('fold').onclick = () => {
    const f = !grid.hidden;
    localStorage.setItem('boxFold.' + key, String(f));
    folded(f);
    icons();
  };
  $('name').title = t('boxHint');
  $('name').onpointerdown = (e) => {
    if (e.button === 0) action('drag').catch(() => note('boxError'));
  };
  $('name').oncontextmenu = (e) => {
    e.preventDefault();
    more();
  };
  // A menu is a single transient surface across all box windows. Any
  // interaction with another box tells the other WebView to close its menu.
  // A click inside the current dialog is left to the command handler, while
  // a click on the modal backdrop closes the dialog without opening another.
  const announceInteraction = (e) => {
    if (panel.open && panel.contains(e.target)) return;
    if (panel.open) panel.close();
    hub.postMessage({ type: 'close-context', key });
  };
  document.addEventListener('pointerdown', announceInteraction, true);
  document.addEventListener('click', announceInteraction, true);
  panel.addEventListener('click', (e) => {
    if (e.target === panel) panel.close();
  });
  // A right-button press can move the WebView target to the modal dialog
  // before the item's bubbling handler sees contextmenu. Prevent the browser
  // menu at capture phase so only FileSort's item menu remains visible.
  document.addEventListener('contextmenu', (e) => e.preventDefault(), true);
  grid.oncontextmenu = (e) => {
    if (e.target.closest('button')) return;
    e.preventDefault();
    more();
  };
  $('add').onclick = browse;
  $('name').ondblclick = rename;
  $('menu').onclick = more;
  $('close').onclick = () => panel.close();
  window.leaveBox = () => send('stop');
  window.dragHint = (on) => {
    document.body.classList.toggle('receiving', on);
    if (on) {
      clearTimeout(timer);
      targetWarning = undefined;
      $('toast').textContent = t('boxDropHint');
      $('toast').hidden = false;
    } else $('toast').hidden = true;
  };
  const files = (e) => Array.from(e.dataTransfer?.types || []).includes('Files');
  for (const type of ['dragenter', 'dragover']) {
    document.addEventListener(type, (e) => {
      if (!files(e)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = e.dataTransfer.effectAllowed === 'link' ? 'link' : 'copy';
      window.dragHint(true);
    });
  }
  document.addEventListener('dragleave', (e) => {
    if (!e.relatedTarget) window.dragHint(false);
  });
  document.addEventListener('drop', (e) => {
    e.preventDefault();
    window.dragHint(false);
    const names = Array.from(e.dataTransfer?.files || [], (f) => f.name);
    if (names.length) send('names', { names });
    else note('boxOnly');
  });
  window.boxDrop = (ids, count) => {
    window.dragHint(false);
    if (ids.length !== count || !ids.length) note('boxOnly');
    else send('drop', { ids });
  };
  window.rememberBox = () => {
    clearTimeout(storageTimer);
    storageTimer = setTimeout(async () => {
      try {
        const r = await action('bounds');
        if (r && r.w > 0 && r.h > 0) localStorage.setItem('boxPos.' + key, JSON.stringify(r));
      } catch {}
    }, 200);
  };
  hub.onmessage = ({ data: m }) => {
    if (m?.type === 'close-context') {
      if (m.key !== key && panel.open) panel.close();
      return;
    }
    if (m?.key !== key) return;
    if (m.type === 'state') render(m);
    if (m.added) note(m.added === 1 ? 'boxAddedOne' : 'boxAdded', m.added);
    if (m.error) note(m.error);
  };
  send('ready');
  setTimeout(() => {
    if (!loaded) send('ready');
  }, 500);
  setTimeout(() => {
    if (!loaded) note('boxError');
  }, 4500);
})();
