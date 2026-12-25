import { afterEach, beforeEach, expect, test } from 'vitest';
import { keepDropsInside } from './drops';

let stop: () => void;
beforeEach(() => {
  stop = keepDropsInside();
});
afterEach(() => {
  stop();
  document.body.replaceChildren();
});

/** Thả `types` lên `target`. `false` là WebKit được làm theo ý nó. */
function drop(target: Element, types: string[], name = 'drop') {
  const event = new Event(name, { bubbles: true, cancelable: true });
  const dataTransfer = { types, dropEffect: 'copy' };
  Object.assign(event, { dataTransfer });
  target.dispatchEvent(event);
  return { isStopped: event.defaultPrevented, effect: dataTransfer.dropEffect };
}

const add = (html: string) => {
  document.body.innerHTML = html;
  return document.body.firstElementChild as Element;
};

test('thả file hay đường link ra ngoài chỗ nhận thì app không bị thay bằng thứ đó', () => {
  const place = add('<div></div>');
  expect(drop(place, ['Files'])).toEqual({ isStopped: true, effect: 'none' });
  expect(drop(place, ['Files'], 'dragover')).toEqual({ isStopped: true, effect: 'none' });
  expect(drop(place, ['text/uri-list', 'text/plain']).isStopped).toBe(true);
  expect(drop(add('<input>'), ['Files']).isStopped).toBe(true);
});

test('kéo chữ vào ô nhập và thả file vào khung soạn vẫn như cũ', () => {
  expect(drop(add('<input>'), ['text/plain']).isStopped).toBe(false);
  expect(drop(add('<div class="cm-content" contenteditable></div>'), ['Files']).isStopped).toBe(
    false,
  );
});

test('chỗ đã tự nhận thì giữ nguyên quyết định của nó', () => {
  const place = add('<div></div>');
  place.addEventListener('dragover', (event) => event.preventDefault());
  expect(drop(place, ['Files'], 'dragover')).toEqual({ isStopped: true, effect: 'copy' });
});
