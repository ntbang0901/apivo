// App được mở cùng một thư mục, như khi gõ `s1post open kho`.
const { found, probe, titles, until, withText } = window.bench;

probe(async () => {
  await until('cây collection', () => withText('[role=treeitem]', 'Phiếu nhập'));
  await until('tên cửa sổ', async () => (await titles()) === '[Kho hàng]');
  found.titles = await titles();
  found.tab = document.querySelector('[role=tab][aria-selected=true]')?.textContent;
});
