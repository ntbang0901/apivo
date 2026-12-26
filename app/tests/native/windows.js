// Nhiều cửa sổ, và link hay thư mục đưa từ ngoài vào.
const { call, found, invoke, probe, titles, until, withText } = window.bench;

probe(async () => {
  const { shop, depot, link } = window.given;
  await until('cây collection', () => withText('[role=treeitem]', 'API cửa hàng'));

  // Mục trên thanh menu tới cửa sổ vừa được dùng.
  await invoke('press_menu', { id: 'window.new' });
  await until('cửa sổ thứ hai', async () => (await titles()) === 'Cửa hàng sách [Cửa hàng sách]');
  await invoke('press_menu', { id: 'window.close' });
  await until('còn một cửa sổ', async () => (await titles()) === '[Cửa hàng sách]');

  // Thư mục đưa từ ngoài vào không lấy chỗ của cửa sổ đang có việc.
  await invoke('arrive', { given: [depot.path] });
  await until('cửa sổ của kho', async () => (await titles()) === 'Cửa hàng sách [Kho hàng]');

  // Link và thư mục của workspace đang mở thì tới đúng cửa sổ của nó, không mở thêm.
  await invoke('arrive', { given: [`${shop.path}/collections`, link] });
  await until('request của link', () => withText('[role=tab][aria-selected=true]', 'Thêm sách'));
  found.afterLink = await titles();
  await invoke('arrive', { given: [depot.path] });
  await until('kho ra trước', async () => (await titles()) === 'Cửa hàng sách [Kho hàng]');

  // Cửa sổ đóng thì workspace của nó cũng đóng, cái còn mở ở cửa sổ khác thì không.
  await call('workspace.info', {}, depot.id);
  await invoke('press_menu', { id: 'window.close' });
  await until('kho được đóng', () =>
    call('workspace.info', {}, depot.id).then(
      () => false,
      () => true,
    ),
  );
  await call('workspace.info', {}, shop.id);
  found.visible = (await invoke('list_windows')).filter(({ visible }) => visible).length;
});
