// Runs in a page of the interface. Gives texts an "E" in front and returns where to measure.
(() => {
  const PARTS = [
    ['address', '#address-display > strong', '.meow-address'], ['input', '#address', '.meow-address'], ['insecure', '#website-warning', '.meow-address'], ['website icon', '#website-icon', '.meow-address'],
    ['zoom', '#zoom', '.meow-address'], ['popup icon', '#popups > svg', '.meow-address'],
    ['tab', '.meow-tab:not(.meow-group-head) .meow-tab-title', '.meow-tab'], ['tab icon', '.meow-tab .meow-site-icon', '.meow-tab'],
    ['group name', '.meow-group-head .meow-tab-title', '.meow-tab'], ['group count', '.meow-tab-count', '.meow-tab'], ['count in pill', '.meow-tab-count', '.meow-tab-count'],
    ['new tab', '.meow-new-tab-label', '#new-tab'], ['bookmark', '.meow-bookmark > span:last-child', '.meow-bookmark'], ['bookmark icon', '.meow-bookmark .meow-site-icon', '.meow-bookmark'], ['no bookmarks', '.meow-bookmark-items > p', '.meow-bookmark-items'],
    ['update', '#update > span', '#update'], ['update in pill', '#update > span', '#update > span'], ['private', '#private > span', '#main-menu'], ['menu icon', '#main-menu > svg', '#main-menu'],
    ['notice', '.meow-notice-content:not([hidden]) > span', '#main-menu'], ['text button', '.meow-notice-content:not([hidden]) > button', '#main-menu'], ['badge', '.meow-badge', '.meow-badge'],
    ['question button', '.meow-question .s2g-button', '.s2g-button'],
    ['app name', '.meow-app-site > strong', '.meow-app-site'], ['app warning', '#app-warning', '.meow-app-site'], ['app address', '#app-address > :last-child', '.meow-app-site'],
    ['suggestion title', '.meow-suggestion-title', '.meow-suggestion'], ['suggestion address', '.meow-suggestion-address', '.meow-suggestion'], ['switch to tab', '.meow-suggestion-switch', '.meow-suggestion'], ['suggestion icon', '.meow-suggestion .meow-site-icon', '.meow-suggestion'],
  ];
  window.undoProbe?.(); const undo = []; window.undoProbe = () => { for (const f of undo.splice(0)) f(); };
  const box = (r) => [r.left, r.top, r.width, r.height], out = [];
  for (const [name, selector, around] of PARTS) {
    const e = [...document.querySelectorAll(selector)].find((e) => e.checkVisibility({ visibilityProperty: true }) && e.getBoundingClientRect().width > 4); if (!e) continue;
    const place = e.closest(around) ?? document.querySelector(around); let rect;
    if (e instanceof HTMLInputElement) {
      if (!e.matches(':focus') && e.value) continue;
      const r = e.getBoundingClientRect(), left = r.left + parseFloat(getComputedStyle(e).paddingLeft); rect = [left + 2, r.top, 5, r.height];
      if (e.value) { if (!e.value.startsWith('E')) { const old = e.value; undo.push(() => { e.value = old; }); e.value = 'E' + old; } e.setSelectionRange(3, 3); } else { if (!e.placeholder.startsWith('E')) { const old = e.placeholder; undo.push(() => { e.placeholder = old; }); e.placeholder = 'E' + old; } }
    } else if (e instanceof SVGElement || e.matches('.meow-site-icon')) rect = box(e.getBoundingClientRect());
    else { const w = document.createTreeWalker(e, 4); let t = w.nextNode(); while (t && !t.data.trim()) t = w.nextNode(); if (!t) continue; if (!t.data.startsWith('E')) { const old = t.data; undo.push(() => { t.data = old; }); t.data = 'E' + old.slice(1); } const g = document.createRange(); g.setStart(t, 0); g.setEnd(t, 1); rect = box(g.getBoundingClientRect()); }
    out.push({ name: e.id === 'address' ? (e.value ? 'typed' : 'placeholder') : name, rect, place: box(place.getBoundingClientRect()) });
  }
  return out;
})()
