chrome.runtime.onMessage.addListener((address) => {
  chrome.tabs.create({ url: address });
});
