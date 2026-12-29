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

/** Drops `types` onto `target`. `false` means WebKit may do as it likes. */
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

test('dropping a file or link outside a drop target does not replace the app with it', () => {
  const place = add('<div></div>');
  expect(drop(place, ['Files'])).toEqual({ isStopped: true, effect: 'none' });
  expect(drop(place, ['Files'], 'dragover')).toEqual({ isStopped: true, effect: 'none' });
  expect(drop(place, ['text/uri-list', 'text/plain']).isStopped).toBe(true);
  expect(drop(add('<input>'), ['Files']).isStopped).toBe(true);
});

test('dragging text into an input and files onto the editor stays as before', () => {
  expect(drop(add('<input>'), ['text/plain']).isStopped).toBe(false);
  expect(drop(add('<div class="cm-content" contenteditable></div>'), ['Files']).isStopped).toBe(
    false,
  );
});

test('a place that already takes them keeps its decision', () => {
  const place = add('<div></div>');
  place.addEventListener('dragover', (event) => event.preventDefault());
  expect(drop(place, ['Files'], 'dragover')).toEqual({ isStopped: true, effect: 'copy' });
});

test('a feature that asked is given files dropped anywhere except places that take them', () => {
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

test('dragging a picture already in the page does not count as an outside file', () => {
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
