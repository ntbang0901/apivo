// This probe starts over every time the page finishes loading.
const { invoke, probe, until } = window.bench;
const TYPED = 'https://a.test/before-reload';

const address = () =>
  [...document.querySelectorAll('[role=combobox][aria-label="URL"]')].find(
    (element) => element.offsetParent !== null,
  );

probe(async () => {
  if (!sessionStorage.getItem('typed')) {
    await until('the app is open', () => document.querySelector('footer'));
    await invoke('press_menu', { id: 'request.new' });
    const field = await until('new request', address);
    field.focus();
    document.execCommand('insertText', false, TYPED);
    sessionStorage.setItem('typed', 'yes');
    await invoke('press_menu', { id: 'window.reload' });
    // This page is about to be replaced by a new one.
    await new Promise(() => {});
  }
  await until('the text is still there after reloading', () => address()?.textContent === TYPED);
});
