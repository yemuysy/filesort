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
    const code = e === 'boxLimit' ? e : 'boxError';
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
  function publish(key) {
    const groups = desk.snapshot();
    const group = groups.find((g) => g.key === key);
    if (!group) return;
    const items = new Map(desk.inventory().map((i) => [i.id, i]));
    hub.postMessage({
      type: 'state',
      key,
      lang,
      group,
      rows: group.ids.map((id) => items.get(id)).filter(Boolean),
      choices: groups.map(({ name, key }) => ({ name, key })),
    });
  }
  async function show(key, save = true) {
    if (pending.has(key) || !desk.snapshot().some((g) => g.key === key)) return;
    pending.add(key);
    try {
      let saved = null;
      try {
        saved = JSON.parse(localStorage.getItem('boxPos.' + key));
      } catch {}
      await call('show', key, saved);
      opened.add(key);
      if (save) record();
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
      record();
    } catch (e) {
      error(e);
    }
  }
  function sync() {
    if (!enabled || !opened.size) return;
    const keys = new Set(desk.snapshot().map((g) => g.key));
    for (const k of opened)
      if (!keys.has(k)) stop(k);
      else publish(k);
  }
  const toggle = (key) => (opened.has(key) ? stop(key) : show(key));
  function menu() {
    desk.dialog(t('boxPreview'), null, null, t('boxHint'));
    const actions = el('div', undefined, 'deskCommands');
    actions.append(desk.btn('boxCreate', () => desk.edit(null, true), 'primary'));
    if (!desk.snapshot().length)
      actions.append(
        desk.btn('boxTemplate', () => {
          desk.dialog(
            t('boxTemplate'),
            'boxCreate',
            () => {
              const keys = desk.starter();
              (async () => {
                for (const key of keys) await show(key);
              })();
            },
            t('boxTemplateHint'),
          );
        }),
      );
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
  hub.onmessage = async ({ data: m }) => {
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
      if (busy || document.querySelector('dialog[open]')) {
        signal(key, 'boxBusy');
        return;
      }
      if (m.action === 'main' || m.action === 'new') {
        if (view !== 'desktop') await navigate('desktop');
        if (m.action === 'new') desk.edit(null, true);
        return;
      }
      if (m.action === 'quit') {
        await call('quit');
        return;
      }
      if (m.action === 'refresh' || m.action === 'drop') {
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
      if (m.action === 'picker') {
        hub.postMessage({ key, type: 'picker', items: desk.inventory() });
        return;
      }
      if (['drop', 'transfer'].includes(m.action)) {
        const dest = m.action === 'drop' ? key : m.dest;
        if (!Array.isArray(m.ids) || !desk.transfer(m.ids, dest, m.before)) signal(key, 'boxOnly');
        else if (view !== 'desktop') sync();
      }
    } catch {
      signal(key, 'boxError');
    }
  };
  function errorMessage() {
    return !$('notice').hidden;
  }
  $('boxMenu').onclick = menu;
  invoke('release_info', { check: false })
    .then((info) => {
      enabled = !!info.windows;
      $('boxMenu').hidden = !enabled;
    })
    .catch(() => {});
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
