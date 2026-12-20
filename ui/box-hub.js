'use strict';
window.boxHub = (() => {
  const desk = desktopPane,
    opened = new Set(),
    pending = new Set();
  const last = 'filesort.lastBoxes.v1',
    hub = new BroadcastChannel('filesort-boxes');
  const modal = $('deskDialog'),
    list = $('deskFields');
  let enabled = false;
  const call = (action, key, saved) => invoke('box_action', { action, key, saved });
  const signal = (key, error) => hub.postMessage({ key, error });
  function error(e) {
    const code = ['boxLimit', 'boxPositionFailed'].includes(e) ? e : 'boxError';
    desk.notify(code);
    if (modal.open) say('deskAlert', t(code));
  }
  function previous() {
    try {
      const keys = JSON.parse(localStorage.getItem(last));
      return Array.isArray(keys)
        ? keys.filter((k) => desk.snapshot().some((g) => g.key === k)).slice(0, 12)
        : [];
    } catch {
      return [];
    }
  }
  function record() {
    localStorage.setItem(last, JSON.stringify([...opened]));
  }
  function viewState() {
    const groups = desk.snapshot();
    const items = new Map(desk.inventory().map((i) => [i.id, i]));
    const binOwner = groups.find((g) =>
      g.ids.some((id) => items.get(id)?.kind === 'recycleBin'),
    )?.key;
    const choices = groups.map(({ name, key }) => ({ name, key }));
    return { groups, items, binOwner, choices };
  }
  function publish(key, state = viewState()) {
    const { groups, items, binOwner, choices } = state;
    const group = groups.find((g) => g.key === key);
    if (!group) return;
    hub.postMessage({
      type: 'state',
      key,
      lang,
      group,
      revision: desk.revision,
      binOwner,
      rows: group.ids.map((id) => items.get(id)).filter(Boolean),
      choices,
    });
  }
  let lastIcons = '',
    collectQueue = Promise.resolve();
  let restoring = false;
  window.desktopLayerNotice = (reason) => {
    if (reason === 'boxPositionFailed') lastIcons = '';
    error(reason);
    for (const key of opened) signal(key, reason);
    if (modal.open && reason === 'boxPositionFailed') {
      const option = document.getElementById('desktopLayer');
      if (option) option.checked = false;
    }
  };
  function collect(force = false, groups) {
    if (restoring && !force) return;
    const ids = (groups ?? desk.snapshot())
      .filter((g) => opened.has(g.key))
      .flatMap((g) => g.ids)
      .sort();
    const next = JSON.stringify(ids);
    if (!force && lastIcons === next) return;
    lastIcons = next;
    collectQueue = collectQueue
      .then(() => invoke('box_collect', { ids }))
      .catch(() => window.desktopLayerNotice('boxPositionFailed'));
    return collectQueue;
  }
  async function show(key, save = true, position = null) {
    if (pending.has(key) || !desk.snapshot().some((g) => g.key === key)) return;
    pending.add(key);
    try {
      let saved = null;
      try {
        saved = JSON.parse(localStorage.getItem('boxPos.' + key));
      } catch {}
      await call('show', key, position || saved);
      opened.add(key);
      if (save) record();
      collect();
      publish(key);
      if (!desk.snapshot().some((g) => g.key === key)) await stop(key);
    } catch (e) {
      error(e);
    } finally {
      pending.delete(key);
    }
  }
  async function stop(key) {
    if (!opened.has(key)) return;
    try {
      await call('stop', key);
      opened.delete(key);
      collect();
      record();
    } catch (e) {
      error(e);
    }
  }
  function sync() {
    if (!enabled || !opened.size) return;
    const state = viewState();
    collect(false, state.groups);
    const keys = new Set(state.groups.map((g) => g.key));
    for (const k of opened)
      if (!keys.has(k)) stop(k);
      else publish(k, state);
  }
  const toggle = (key) => (opened.has(key) ? stop(key) : show(key));
  async function settings() {
    desk.dialog(t('boxSystemOptions'), null, null);
    const read = (action = 'read', on = false) =>
      invoke('box_settings', { action, on, zh: lang === 0 });
    const report = (e) => say('deskAlert', t(Object.hasOwn(messages, e) ? e : 'boxSettingFailed'));
    const token = el('div');
    list.append(token);
    const update = (state) => {
      if (!token.isConnected) return;
      token.replaceChildren();
      for (const [action, title, explain] of [
        ['background', 'boxKeep', 'boxKeepInfo'],
        ['collect', 'boxCollect', 'boxCollectInfo'],
        ['login', 'boxStart', 'boxLoginInfo'],
        ['menu', 'boxContext', 'boxContextInfo'],
      ]) {
        const field = el('input');
        field.type = 'checkbox';
        field.checked = state[action];
        if (action === 'collect') field.id = 'desktopLayer';
        const disabled = action === 'login' && state.disabled;
        const conflict = state[action + 'Conflict'];
        field.disabled = conflict || (disabled && !field.checked);
        const caption = el('label', undefined, 'boxSwitch');
        caption.append(field, el('strong', t(title)));
        const hint = el('p', t(explain));
        hint.id = 'about-' + action;
        field.setAttribute('aria-describedby', hint.id);
        token.append(caption, hint);
        if (conflict || disabled)
          token.append(el('p', t(conflict ? 'boxSettingConflict' : 'boxSystemOff'), 'danger'));
        field.onchange = async () => {
          const on = field.checked;
          token.inert = true;
          say('deskAlert', '');
          try {
            const next = await read(action, on);
            if (next[action] !== on) throw 'boxSettingFailed';
            update(next);
            if (action === 'collect') collect(true);
          } catch (e) {
            field.checked = !on;
            report(e);
          } finally {
            token.inert = false;
            token
              .querySelectorAll('input')
              [['background', 'collect', 'login', 'menu'].indexOf(action)]?.focus();
          }
        };
      }
    };
    try {
      update(await read());
    } catch (e) {
      if (token.isConnected) report(e);
    }
  }
  function menu() {
    desk.dialog(t('boxPreview'), null, null, t('boxHint'));
    const actions = el('div', undefined, 'deskCommands');
    actions.append(
      desk.btn(
        'boxCreate',
        () => {
          modal.close();
          window.createFileSortBox();
        },
        'primary',
      ),
    );
    actions.append(desk.btn('deskLayout', () => desk.layouts()));
    actions.append(desk.btn('boxSystemOptions', settings));
    if (previous().some((k) => !opened.has(k)))
      actions.append(
        desk.btn('boxReopen', async () => {
          const keys = previous();
          modal.close();
          for (const k of keys) await show(k, false);
        }),
      );
    list.append(actions);
    const grid = el('div', undefined, 'boxRows');
    for (const g of desk.snapshot()) {
      const row = el('div', undefined, 'boxRow');
      row.append(
        el('strong', g.name),
        desk.btn(opened.has(g.key) ? 'boxStop' : 'boxShow', async () => {
          modal.close();
          await toggle(g.key);
        }),
      );
      grid.append(row);
    }
    list.append(grid);
    if (opened.size) {
      list.append(el('p', t('boxHintClose')));
      const buttons = el('div', undefined, 'deskCommands');
      for (const [msg, action] of [
        ['boxArrange', 'arrange'],
        ['boxHide', 'hide'],
      ]) {
        buttons.append(
          desk.btn(msg, () => {
            modal.close();
            call(action).catch(error);
          }),
        );
      }
      list.append(buttons);
    } else if (!grid.childElementCount) list.append(el('p', t('boxEmptyHint')));
  }
  let queue = Promise.resolve();
  hub.onmessage = ({ data }) => {
    queue = queue.then(() => receive(data)).catch(error);
  };
  async function receive(m) {
    if (
      !enabled ||
      !m ||
      typeof m.action !== 'string' ||
      (!opened.has(m.key) && !pending.has(m.key))
    )
      return;
    const key = m.key;
    try {
      if (m.action === 'ready') {
        publish(key);
        return;
      }
      if (m.action === 'stop') {
        await stop(key);
        return;
      }
      if (m.action === 'rename') {
        if (!desk.rename(key, m.name)) signal(key, 'deskGroupInvalid');
        else sync();
        return;
      }
      if (m.action === 'new') {
        window.createFileSortBox();
        return;
      }
      const adding = ['drop', 'names', 'addRecycleBin'].includes(m.action);
      if (adding) {
        for (let n = 0; busy && n < 40; n++) await new Promise((r) => setTimeout(r, 50));
      }
      if (
        busy ||
        (document.querySelector('dialog[open]') && !adding && m.action !== 'transfer')
      ) {
        signal(key, 'boxBusy');
        return;
      }
      if (m.action === 'main') {
        if (view !== 'desktop') await navigate('desktop');
        else await desk.refresh();
        return;
      }
      if (m.action === 'quit') {
        await window.quitFileSort();
        return;
      }
      if (adding || m.action === 'refresh') {
        await desk.refresh();
        if (errorMessage()) {
          signal(key, 'deskUnavailable');
          return;
        }
        if (m.action === 'refresh') {
          sync();
          return;
        }
      }
      if (m.action === 'addRecycleBin') {
        // Resolve the system item in the fresh native catalog, never by a dropped name.
        const bin = desk.inventory().find((i) => i.kind === 'recycleBin' && i.state === 'available');
        if (!bin) {
          signal(key, 'boxBinUnavailable');
          return;
        }
        if (desk.snapshot().some((g) => g.key === key && g.ids.includes(bin.id))) return;
        m = { action: 'drop', ids: [bin.id] };
      }
      if (m.action === 'names') {
        const ids = [];
        for (const name of m.names) {
          const matches = desk
            .inventory()
            .filter(
              (i) =>
                i.kind !== 'recycleBin' &&
                [i.name, i.name.replace(/\.lnk$/i, '')].some(
                  (s) => s.toLowerCase() === name.toLowerCase(),
                ),
            );
          if (matches.length !== 1) {
            signal(key, 'boxOnly');
            return;
          }
          ids.push(matches[0].id);
        }
        m.action = 'drop';
        m.ids = ids;
      }
      if (['drop', 'transfer'].includes(m.action)) {
        const dest = m.action === 'drop' ? key : m.dest;
        if (!Array.isArray(m.ids) || !desk.transfer(m.ids, dest, m.before)) signal(key, 'boxOnly');
        else {
          if (view !== 'desktop') sync();
          if (m.action === 'drop') hub.postMessage({ key, added: m.ids.length });
        }
      }
    } catch {
      signal(key, 'boxError');
    }
  }
  function errorMessage() {
    return !$('notice').hidden;
  }
  $('boxMenu').onclick = menu;
  $('boxPrefs').onclick = settings;
  async function exposeFailure(e) {
    await call('reveal').catch(() => {});
    error(e);
  }
  async function start(mode) {
    if (mode === 'normal') return;
    const keys = previous();
    if (mode === 'restore' && !keys.length) {
      await call('quit');
      return;
    }
    const position = mode === 'new' ? await call('cursor') : null;
    while (busy) await new Promise((r) => setTimeout(r, 50));
    if (view !== 'desktop') await navigate('desktop');
    if (mode === 'restore' || mode === 'reopen') {
      restoring = true;
      try {
        for (const key of keys) await show(key, false);
      } finally {
        restoring = false;
        collect();
      }
      if (!opened.size) await call(mode === 'restore' ? 'quit' : 'reveal');
    } else if (mode === 'new') {
      if (opened.size >= 12) throw 'boxLimit';
      const key = desk.emptyBox();
      if (!key) throw 'boxError';
      await show(key, true, position);
      if (!opened.has(key)) throw 'boxError';
    }
  }
  invoke('release_info', { check: false })
    .then(async (info) => {
      enabled = !!info.windows;
      $('boxMenu').hidden = $('boxPrefs').hidden = !enabled;
      if (!enabled) return;
      if ($('appSettings').open) graphicsMode();
      if (view === 'desktop') desk.render();
      // Only on an explicit reopen, never on focus changes or an idle timer.
      window.refreshFileSortDesktop = () => {
        if (view === 'desktop' && !busy && !document.querySelector('dialog[open]'))
          return desk.refresh();
      };
      window.createFileSortBox = () => start('new').catch(exposeFailure);
      window.restoreFileSortBoxes = () => start('reopen').catch(exposeFailure);
      window.fileSortPreferences = () => {
        if (!document.querySelector('dialog[open]')) settings();
      };
      window.quitFileSort = async () => {
        if (busy) {
          await call('reveal');
          desk.notify('boxBusy');
          return;
        }
        await call('quit').catch(exposeFailure);
      };
      const locale = () => invoke('tray_language', { zh: lang === 0 }).catch(() => false);
      $('lang').addEventListener('change', () => {
        locale();
        sync();
      });
      const keep = await locale();
      const mode = await invoke('box_mode');
      if (mode === 'new' || window.pendingFileSortBox) {
        if (keep && previous().length) await start('reopen');
        await start('new');
      } else await start(mode === 'normal' && keep && previous().length ? 'reopen' : mode);
    })
    .catch(exposeFailure);
  return {
    get enabled() {
      return enabled;
    },
    has: (k) => opened.has(k),
    sync,
    show,
    toggle,
  };
})();
