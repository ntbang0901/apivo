// The app was started with a folder, as `s1post open <folder>` does.
const { found, probe, titles, until, withText } = window.bench;

probe(async () => {
  await until('collection tree', () => withText('[role=treeitem]', 'Phiếu nhập'));
  await until('window title', async () => (await titles()) === '[Kho hàng]');
  found.titles = await titles();
  found.tab = document.querySelector('[role=tab][aria-selected=true]')?.textContent;
});
