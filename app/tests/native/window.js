// Only checks what the browser build does not have.
const { call, found, invoke, probe, until, withText } = window.bench;

probe(async () => {
  const engineCall = (method, params) => call(method, params, window.given.shop.id);

  // The engine answers and reports changes over IPC.
  (await until('collection tree', () => withText('[role=treeitem]', 'API cửa hàng'))).click();
  (await until('folder', () => withText('[role=treeitem]', 'Sách'))).click();
  (await until('request', () => withText('[role=treeitem]', 'Danh sách sách'))).click();
  await until('request editor', () => document.querySelector('[role=combobox][aria-label="URL"]'));
  (await until('Send button', () => withText('button', 'Send'))).click();
  await until('response', () => withText('main', '200 OK') ?? withText('body', '200 OK'));
  await engineCall('item.create', {
    doc: { kind: 'collection', name: 'Made outside' },
    place: {},
  });
  await until('the tree change arrives', () => withText('[role=treeitem]', 'Made outside'));

  // Styles that CodeMirror inserts are not blocked by the content security policy.
  const editor = document.querySelector('.cm-editor');
  found.editorDisplay = getComputedStyle(editor).display;

  // Response content reaches an image element and the preview frame, and scripts of that page do not run.
  const responseUrl = async (path) => {
    const doc = { name: 'Try', method: 'GET', url: window.given.server + path };
    const { id } = await engineCall('request.send', { send: path, request: { doc } });
    return `s1blob://localhost/${encodeURIComponent(`response/${id}`)}`;
  };
  const image = new Image();
  image.src = await responseUrl('/image');
  await until('image through s1blob', () => image.naturalWidth === 160);
  const page = document.createElement('iframe');
  page.sandbox = '';
  page.src = await responseUrl('/page');
  let isLoaded = false;
  page.onload = () => {
    isLoaded = true;
  };
  document.body.append(page);
  await until('HTML page through s1blob', () => isLoaded);
  found.hacked = 'hacked' in window;

  // Permissions: a call with wrong parameters is refused for the parameters, not as forbidden.
  found.forbidden = [];
  for (const [command, wrong] of [
    ['plugin:dialog|open', { options: 1 }],
    ['plugin:dialog|save', { options: 1 }],
    ['plugin:opener|open_url', { url: 1 }],
    ['plugin:opener|reveal_item_in_dir', { paths: 1 }],
    ['plugin:clipboard-manager|write_text', { text: 1 }],
    ['plugin:notification|is_permission_granted', {}],
    ['plugin:notification|notify', { options: 1 }],
    ['plugin:window|start_dragging', { label: 'none' }],
    ['plugin:window|internal_toggle_maximize', { label: 'none' }],
    ['plugin:window|is_fullscreen', { label: 'none' }],
  ]) {
    const problem = await invoke(command, wrong).then(
      () => '',
      (error) => String(error),
    );
    if (/not allowed|not found\. Did you|Plugin not found/.test(problem)) {
      found.forbidden.push(`${command}: ${problem}`);
    }
  }

  // No other page replaces the app, not even a link dropped on the window by mistake.
  location.assign(`${window.given.server}/page`);
  await new Promise((done) => setTimeout(done, 500));
  found.steps.push('the page is still there');

  // The WebKit context menu, made for web pages, does not show on empty space.
  const press = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  document.querySelector('header').dispatchEvent(press);
  found.webMenu = press.defaultPrevented ? 'blocked' : 'shown';

  // A menu bar item runs its command.
  await invoke('press_menu', { id: 'app.settings' });
  await until('settings page', () => withText('h1, h2, h3', 'Appearance'));

  // Quit right after typing: the text is saved before the app closes.
  await invoke('press_menu', { id: 'request.new' });
  const field = await until('new request', () =>
    [...document.querySelectorAll('[role=combobox][aria-label="URL"]')].find(
      (element) => element === document.activeElement,
    ),
  );
  field.focus();
  document.execCommand('insertText', false, 'https://a.test/just-typed');
  found.typed = field.textContent;
});
