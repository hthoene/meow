const report = () => {
  document.title = `content script ${location.pathname} ${document.visibilityState}`;
};
document.addEventListener('visibilitychange', report);
report();
if (location.pathname === '/start') {
  chrome.runtime.sendMessage(`${location.origin}/from-extension`);
}
