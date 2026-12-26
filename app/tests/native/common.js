// Phần chung của các đoạn thử. Chạy trong trang của cửa sổ Tauri thật.
{
  const { invoke } = window.__TAURI_INTERNALS__;
  const found = { steps: [], problems: window.problems, failure: null };

  async function until(name, find, limit = 15_000) {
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
  }

  const withText = (selector, text) =>
    [...document.querySelectorAll(selector)].find((element) => element.textContent.includes(text));

  const call = (method, params = {}, workspace = null) =>
    invoke('call', { workspace, method, params });

  const titles = async () => {
    const windows = await invoke('list_windows');
    return windows.map(({ title, front }) => (front ? `[${title}]` : title)).join(' ');
  };

  /** Hỏng ở đâu cũng ghi báo cáo, rồi tắt app như khi người dùng chọn Thoát. */
  async function probe(work) {
    try {
      await work();
    } catch (error) {
      found.failure = error?.message ? `${error.message}\n${error.stack}` : JSON.stringify(error);
      found.page = document.body.textContent.slice(0, 3000);
      found.titles = await titles();
    }
    await invoke('report', { found });
    await invoke('press_menu', { id: 'quit' });
  }

  window.bench = { call, found, invoke, probe, titles, until, withText };
}
