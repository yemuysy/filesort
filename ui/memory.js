'use strict';
(() => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke || !navigator.userAgent.includes('Windows')) return;

  let low = false;
  let timer;
  function setIdle(idle) {
    if (low === idle) return;
    low = idle;
    invoke('webview_memory', { idle }).catch(() => {
      if (low === idle) low = !idle;
    });
  }

  // A native Explorer drag can enter a box without DOM drag events or focus.
  const box = document.getElementById('grid') && document.body;
  const inactive = () =>
    (document.hidden || !document.hasFocus()) && !box?.classList.contains('receiving');
  function review() {
    clearTimeout(timer);
    if (!inactive()) {
      setIdle(false);
      return;
    }
    timer = setTimeout(() => {
      if (inactive()) setIdle(true);
    }, 15000);
  }
  function engage() {
    setIdle(false);
    review();
  }

  window.addEventListener('focus', engage);
  window.addEventListener('blur', review);
  document.addEventListener('visibilitychange', review);
  for (const event of ['dragenter', 'pointerdown', 'keydown', 'wheel'])
    window.addEventListener(event, engage, { capture: true, passive: true });
  if (box)
    new MutationObserver(review).observe(box, { attributes: true, attributeFilter: ['class'] });
  review();
})();
