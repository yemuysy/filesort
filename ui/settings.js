// The native macOS Settings window loads only preferences, without the organizer.
'use strict';
(()=>{
 const $=id=>document.getElementById(id);
 const invoke=window.__TAURI__.core.invoke;
 let current='auto';
 try {
    const saved=localStorage.getItem('locale');
    if(['zh','en','auto'].includes(saved))current=saved;
 }catch { /* Keep the system language. */ }
 function draw(){
    const zh=(current==='auto'?navigator.language:current).toLowerCase().startsWith('zh');
    document.documentElement.lang=zh?'zh-CN':'en';
    document.querySelectorAll('[data-t]').forEach(el=>el.textContent=messages[el.dataset.t][zh?0:1]);
    document.title=$('prefTitle').textContent;
    $('lang').value=current;
    invoke('settings_language',{zh}).catch(()=>{});
 }
 $('lang').onchange=()=>{
    try{localStorage.setItem('locale',$('lang').value);}
    catch{
      $('lang').value=current;
      $('prefAlert').textContent=messages.settingsSavedError[document.documentElement.lang==='zh-CN'?0:1];
      return;
    }
    $('prefAlert').textContent='';
    current=$('lang').value;
    draw();
 };
 const dismiss=()=>invoke('dismiss_settings').catch(()=>window.close());
 document.querySelector('form').onsubmit=e=>{
    if(e.defaultPrevented)return;
    e.preventDefault();dismiss();
 };
 document.addEventListener('keydown',e=>{
    if(e.key==='Escape'&&!textKeys.skip(e)&&!document.querySelector('dialog[open]')){
      e.preventDefault();dismiss();
    }
 });
 draw();
})();
