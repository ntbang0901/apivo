// Đoạn này chạy lại từ đầu mỗi khi trang tải xong.
const { invoke, probe, until } = window.bench;
const TYPED = 'https://a.test/truoc-khi-tai-lai';

const address = () =>
  [...document.querySelectorAll('[role=combobox][aria-label="Địa chỉ"]')].find(
    (element) => element.offsetParent !== null,
  );

probe(async () => {
  if (!sessionStorage.getItem('đã gõ')) {
    await until('app mở xong', () => document.querySelector('footer'));
    await invoke('press_menu', { id: 'request.new' });
    const field = await until('request mới', address);
    field.focus();
    document.execCommand('insertText', false, TYPED);
    sessionStorage.setItem('đã gõ', 'rồi');
    await invoke('press_menu', { id: 'window.reload' });
    // Trang này sắp bị thay bằng trang mới.
    await new Promise(() => {});
  }
  await until('chữ vẫn còn sau khi tải lại', () => address()?.textContent === TYPED);
});
