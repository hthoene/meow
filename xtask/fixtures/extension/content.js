document.title = `content script ${location.pathname}`;
if (location.pathname === '/start') {
  chrome.runtime.sendMessage(`${location.origin}/from-extension`);
}
