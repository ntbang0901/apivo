import { expect, test } from 'vitest';
import { keepWebMenuAway } from './webMenu';

document.body.innerHTML = `
  <div id="blank">Trống</div>
  <input id="field" />
  <div id="code" contenteditable="true"><span id="inside">chữ</span></div>
  <div id="ours">Có menu riêng</div>
`;
document.getElementById('ours')?.addEventListener('contextmenu', (event) => event.preventDefault());
keepWebMenuAway();

const point = (id: string) => {
  const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  document.getElementById(id)?.dispatchEvent(event);
  return event.defaultPrevented ? 'chặn' : 'hiện';
};

test('the page menu only shows where text is typed, where it has Cut, Copy and Paste', () => {
  expect(point('blank')).toBe('chặn');
  expect(point('field')).toBe('hiện');
  expect(point('inside')).toBe('hiện');
  expect(point('ours')).toBe('chặn');
});

test('with text selected you can still copy by right click', () => {
  getSelection()?.selectAllChildren(document.getElementById('blank') as HTMLElement);
  expect(point('blank')).toBe('hiện');
  getSelection()?.removeAllRanges();
  expect(point('blank')).toBe('chặn');
});
