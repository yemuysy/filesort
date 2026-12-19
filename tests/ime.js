// Synthetic DOM events only. No native keyboard, shell, clipboard or input service.
// 只用合成事件，不调用真实键盘、系统外壳、剪贴板或输入法。
function checkNameInput(input, dialog, name) {
  const check = (ok, state) => {
    if (!ok) throw Error('IME ' + state);
  };
  const pulse = (key, options = {}) => {
    const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...options });
    if (options.handled) event.preventDefault();
    input.dispatchEvent(event);
    return event;
  };
  const release = () => input.dispatchEvent(new KeyboardEvent('keyup', { bubbles: true }));
  const cancel = () => dialog.dispatchEvent(new Event('cancel', { cancelable: true }));
  const compose = (type) => input.dispatchEvent(new CompositionEvent(type, { bubbles: true }));
  const intact = (state) => {
    check(dialog.open && document.activeElement === input && input.value === name, state);
  };
  input.value = name;
  intact('focus');
  compose('compositionstart');
  check(!pulse('Enter').defaultPrevented, 'candidate Enter stolen');
  if (input.form) input.form.requestSubmit();
  intact('composition Enter');
  release();
  pulse('Escape');
  compose('compositionend');
  check(!cancel(), 'cancel after compositionend');
  release();
  for (const opts of [{ isComposing: true }, { keyCode: 229 }, { repeat: true }, { handled: true }]) {
    const event = pulse('Enter', opts);
    if (!opts.repeat && !opts.handled) check(!event.defaultPrevented, 'IME consumed');
    if (input.form && !opts.handled) input.form.requestSubmit();
    intact('Enter ' + JSON.stringify(opts));
    release();
  }
  for (const opts of [{ isComposing: true }, { keyCode: 229 }, { repeat: true }]) {
    pulse(opts.keyCode ? 'Process' : 'Escape', { code: 'Escape', ...opts });
    check(!cancel(), 'Escape ' + JSON.stringify(opts));
    release();
  }
  intact('candidate escape');
  pulse('Escape');
  check(cancel(), 'regular escape blocked');
  release();
  // dispatchEvent does not perform the trusted browser's default action.
  // 合成 cancel 不会自动关闭对话框，普通取消只核对它未被阻止。
  return () => {
    const event = pulse('Enter');
    if (input.form && !event.defaultPrevented) input.form.requestSubmit();
    release();
    check(!dialog.open, 'confirmation');
  };
}

// The macOS settings document uses a mock host here. No native macOS window.
// 这里只验证设置文档与模拟宿主之间的交互，不启动 macOS 原生窗口。
if (location.hash.includes('settings')) {
  const locale = location.hash.slice(1, 3);
  localStorage.setItem('locale', locale);
  let dismissed = 0;
  window.__TAURI__ = { core: { invoke: async (cmd) => {
    if (cmd === 'dismiss_settings') dismissed++;
    else if (cmd !== 'settings_language') throw Error(cmd);
  } } };
  window.addEventListener('load', () => {
    try {
      const lang = document.getElementById('lang');
      if (lang.value !== locale) throw Error('locale');
      for (const opts of [{ isComposing: true }, { keyCode: 229 }, { repeat: true }]) {
        lang.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, ...opts }));
        lang.form.requestSubmit();
        if (dismissed) throw Error('premature dismissal');
        lang.dispatchEvent(new KeyboardEvent('keyup', { key: 'Escape', bubbles: true }));
      }
      lang.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      if (dismissed !== 1) throw Error('ordinary Escape');
      document.getElementById('finishPrefs').click();
      if (dismissed !== 2) throw Error('ordinary click');
      document.body.dataset.qa = 'pass';
    } catch (err) {
      document.body.dataset.qa = String(err);
    }
  });
}
