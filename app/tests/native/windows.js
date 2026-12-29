// Several windows, and links or folders handed in from outside.
const { call, found, invoke, probe, titles, until, withText } = window.bench;

probe(async () => {
  const { shop, depot, link } = window.given;
  await until('collection tree', () => withText('[role=treeitem]', 'API cửa hàng'));

  // A menu bar item goes to the window used last.
  await invoke('press_menu', { id: 'window.new' });
  await until('second window', async () => (await titles()) === 'Cửa hàng sách [Cửa hàng sách]');
  await invoke('press_menu', { id: 'window.close' });
  await until('one window left', async () => (await titles()) === '[Cửa hàng sách]');

  // A folder handed in from outside does not take over a window that is in use.
  await invoke('arrive', { given: [depot.path] });
  await until('window of the second workspace', async () => (await titles()) === 'Cửa hàng sách [Kho hàng]');

  // Links and folders of an open workspace reach its own window, without opening another.
  await invoke('arrive', { given: [`${shop.path}/collections`, link] });
  await until('request of the link', () => withText('[role=tab][aria-selected=true]', 'Thêm sách'));
  found.afterLink = await titles();
  await invoke('arrive', { given: [depot.path] });
  await until('second workspace comes to the front', async () => (await titles()) === 'Cửa hàng sách [Kho hàng]');

  // Closing a window closes its workspace; one still open in another window stays.
  await call('workspace.info', {}, depot.id);
  await invoke('press_menu', { id: 'window.close' });
  await until('second workspace is closed', () =>
    call('workspace.info', {}, depot.id).then(
      () => false,
      () => true,
    ),
  );
  await call('workspace.info', {}, shop.id);
  found.visible = (await invoke('list_windows')).filter(({ visible }) => visible).length;
});
