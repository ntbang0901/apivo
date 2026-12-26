import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { keepDropsInside, useFileDrag } from './drops';
import { register } from './registry';

let isReady = false;
const take = vi.fn();
register({
  id: 'test',
  fileDrops: [{ id: 'test', order: 1, accepts: () => isReady, overlay: () => null, take }],
});

let stop: () => void;
beforeEach(() => {
  stop = keepDropsInside();
});
afterEach(() => {
  stop();
  isReady = false;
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

test('tính năng đã xin nhận thì được đưa file thả ở bất cứ đâu, trừ chỗ tự nhận', () => {
  isReady = true;
  const place = add('<div></div>');
  expect(drop(place, ['Files'], 'dragover')).toEqual({ isStopped: true, effect: 'copy' });
  expect(useFileDrag.getState().taker?.id).toBe('test');
  drop(add('<div class="cm-content" contenteditable></div>'), ['Files']);
  expect(useFileDrag.getState().taker).toBeNull();
  expect(take).not.toHaveBeenCalled();
  drop(add('<div></div>'), ['Files']);
  expect(take).toHaveBeenCalledOnce();
});

test('kéo một tấm ảnh có sẵn trong trang không bị coi là file từ ngoài', () => {
  isReady = true;
  const place = add('<div></div>');
  drop(place, [], 'dragstart');
  expect(drop(place, ['Files'], 'dragover').effect).toBe('none');
  drop(place, [], 'dragend');
  expect(drop(place, ['Files'], 'dragover').effect).toBe('copy');
  drop(place, [], 'dragstart');
  drop(place, ['text/plain']);
  expect(drop(place, ['Files'], 'dragover').effect).toBe('copy');
});
