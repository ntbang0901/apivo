// Trang không trả lời nữa, như khi nó bị treo hay đã chết.
const { found, invoke, until, withText } = window.bench;

(async () => {
  await until('khung chính', () => withText('[role=treeitem]', 'API cửa hàng'));
  await invoke('report', { found });
  window.__TAURI_INTERNALS__.invoke = () => new Promise(() => {});
  await invoke('plugin:window|close', { label: 'main' });
})();
