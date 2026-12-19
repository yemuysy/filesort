'use strict';
// The IME can finish composition before the same key triggers cancel or submit.
// 选词结束后，同一次按键仍可能触发关闭或提交，按键释放后再接受下一次操作。
const textKeys = (() => {
  let composing = false;
  let reserved = false;
  const skip = (e) => composing || e.isComposing || e.keyCode === 229 || e.repeat || e.defaultPrevented;
  const clearPress = () => { reserved = false; };
  document.addEventListener('compositionstart', () => { composing = true; }, true);
  document.addEventListener('compositionend', () => { composing = false; }, true);
  document.addEventListener('keydown', (e) => { reserved = skip(e); }, true);
  document.addEventListener('keyup', clearPress, true);
  document.addEventListener('pointerdown', clearPress, true);
  document.addEventListener('focusout', () => {
    composing = false;
    clearPress();
  }, true);
  function guard(e) {
    if (composing || reserved) e.preventDefault();
  }
  document.addEventListener('cancel', guard, true);
  document.addEventListener('submit', guard, true);
  return { skip };
})();
