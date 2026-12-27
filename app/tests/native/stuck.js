// Trang không trả lời nữa: script của nó chạy mãi, nên lời xin đóng tới mà không ai nghe.
const { found, invoke, until, withText } = window.bench;

(async () => {
  await until('khung chính', () => withText('[role=treeitem]', 'API cửa hàng'));
  await invoke('report', { found });
  void invoke('plugin:window|close', { label: 'main' });
  for (;;);
})();
