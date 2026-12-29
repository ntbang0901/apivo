// The page stops answering: its script runs forever, so the request to close reaches nobody.
const { found, invoke, until, withText } = window.bench;

(async () => {
  await until('main window', () => withText('[role=treeitem]', 'API cửa hàng'));
  await invoke('report', { found });
  void invoke('plugin:window|close', { label: 'main' });
  for (;;);
})();
