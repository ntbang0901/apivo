// Chạy trong trang của cửa sổ Tauri thật. Chỉ thử những gì bản chạy trong trình duyệt không có.
(async () => {
  const { invoke } = window.__TAURI_INTERNALS__;
  const found = { steps: [], problems: window.problems, failure: null };
  const until = async (name, find, limit = 15_000) => {
    const end = Date.now() + limit;
    for (;;) {
      const value = await find();
      if (value) {
        found.steps.push(name);
        return value;
      }
      if (Date.now() > end) throw new Error(`đợi mãi không thấy: ${name}`);
      await new Promise((done) => setTimeout(done, 40));
    }
  };
  const withText = (selector, text) =>
    [...document.querySelectorAll(selector)].find((element) => element.textContent.includes(text));
  const call = (method, params = {}, workspace = null) =>
    invoke('call', { workspace, method, params });
  const engineCall = async (method, params) => {
    const [{ id }] = await call('workspace.recent');
    return call(method, params, id);
  };

  try {
    // Phần ruột trả lời và báo tin được qua IPC.
    (await until('cây collection', () => withText('[role=treeitem]', 'API cửa hàng'))).click();
    (await until('folder', () => withText('[role=treeitem]', 'Sách'))).click();
    (await until('request', () => withText('[role=treeitem]', 'Danh sách sách'))).click();
    await until('khung soạn', () =>
      document.querySelector('[role=combobox][aria-label="Địa chỉ"]'),
    );
    (await until('nút gửi', () => withText('button', 'Gửi'))).click();
    await until('response', () => withText('main', '200 OK') ?? withText('body', '200 OK'));
    await engineCall('item.create', {
      doc: { kind: 'collection', name: 'Tạo từ bên ngoài' },
      place: {},
    });
    await until('tin báo cây đổi', () => withText('[role=treeitem]', 'Tạo từ bên ngoài'));

    // Kiểu dáng do CodeMirror tự chèn không bị luật bảo mật chặn.
    const editor = document.querySelector('.cm-editor');
    found.editorDisplay = getComputedStyle(editor).display;

    // Nội dung response tới được thẻ ảnh và khung xem trước, còn script của trang đó thì không chạy.
    const responseUrl = async (path) => {
      const doc = { name: 'Thử', method: 'GET', url: window.testServer + path };
      const { id } = await engineCall('request.send', { send: path, request: { doc } });
      return `s1blob://localhost/${encodeURIComponent(`response/${id}`)}`;
    };
    const image = new Image();
    image.src = await responseUrl('/image');
    await until('ảnh qua s1blob', () => image.naturalWidth === 160);
    const page = document.createElement('iframe');
    page.sandbox = '';
    page.src = await responseUrl('/page');
    let isLoaded = false;
    page.onload = () => {
      isLoaded = true;
    };
    document.body.append(page);
    await until('trang HTML qua s1blob', () => isLoaded);
    found.hacked = 'hacked' in window;

    // Quyền: gọi với tham số sai thì phải bị chê tham số, chứ không phải bị cấm.
    found.forbidden = [];
    for (const [command, wrong] of [
      ['plugin:dialog|open', { options: 1 }],
      ['plugin:dialog|save', { options: 1 }],
      ['plugin:opener|open_url', { url: 1 }],
      ['plugin:opener|reveal_item_in_dir', { paths: 1 }],
      ['plugin:clipboard-manager|write_text', { text: 1 }],
      ['plugin:notification|is_permission_granted', {}],
      ['plugin:notification|notify', { options: 1 }],
      ['plugin:window|start_dragging', { label: 'không có' }],
      ['plugin:window|internal_toggle_maximize', { label: 'không có' }],
      ['plugin:window|is_fullscreen', { label: 'không có' }],
    ]) {
      const problem = await invoke(command, wrong).then(
        () => '',
        (error) => String(error),
      );
      if (/not allowed|not found\. Did you|Plugin not found/.test(problem)) {
        found.forbidden.push(`${command}: ${problem}`);
      }
    }

    // Trang của app không bị trang khác thay thế, dù là do thả nhầm một đường link vào cửa sổ.
    location.assign(`${window.testServer}/page`);
    await new Promise((done) => setTimeout(done, 500));
    found.steps.push('trang vẫn còn');

    // Mục trên thanh menu chạy đúng lệnh.
    await invoke('press_menu', { id: 'app.settings' });
    await until('trang cài đặt', () => withText('h1, h2, h3', 'Giao diện'));

    // Gõ xong tắt ngay: chữ phải được ghi trước khi app tắt.
    await invoke('press_menu', { id: 'request.new' });
    const field = await until('request mới', () =>
      [...document.querySelectorAll('[role=combobox][aria-label="Địa chỉ"]')].find(
        (element) => element === document.activeElement,
      ),
    );
    field.focus();
    document.execCommand('insertText', false, 'https://a.test/vua-go-xong');
    found.typed = field.textContent;
  } catch (error) {
    found.failure = error?.message ? `${error.message}\n${error.stack}` : JSON.stringify(error);
    found.page = document.body.textContent.slice(0, 3000);
  }
  await invoke('report', { found });
  await invoke('press_menu', { id: 'quit' });
})();
