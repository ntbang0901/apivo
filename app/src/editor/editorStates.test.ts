import { Text } from '@codemirror/state';
import { beforeEach, expect, test, vi } from 'vitest';
import { useTabs } from '@/state/tabs';
import { type Saved, savedState, saveState } from './editorStates';

const MB = 1024 * 1024;

const saved = (length: number) => ({ doc: Text.of(['x'.repeat(length)]) }) as Saved;

function open(...ids: string[]) {
  const tabs = ids.map((id) => ({ id: `item:${id}`, data: { type: 'item', id } }));
  useTabs.setState({ model: { version: 1, root: { type: 'tabset', id: 'main', tabs } } });
}

beforeEach(() => {
  vi.useFakeTimers();
  open();
});

test('khung soạn chữ lớn không được nhớ quá mức, khung vừa rời thì luôn còn', () => {
  saveState('ws a body', saved(5 * MB));
  saveState('ws b body', saved(10));
  saveState('ws c body', saved(5 * MB));
  expect(savedState('ws a body')).toBeUndefined();
  expect(savedState('ws b body')).toBeDefined();
  expect(savedState('ws c body')).toBeDefined();
  saveState('ws d body', saved(20 * MB));
  expect(savedState('ws d body')).toBeDefined();
});

test('đóng tab thì chữ lớn của nó được bỏ, chữ nhỏ giữ để mở lại còn hoàn tác được', () => {
  open('e', 'f');
  saveState('ws e body', saved(2 * MB));
  saveState('ws e docs', saved(10));
  saveState('ws f body', saved(2 * MB));
  open('f');
  vi.runAllTimers();
  expect(savedState('ws e body')).toBeUndefined();
  expect(savedState('ws e docs')).toBeDefined();
  expect(savedState('ws f body')).toBeDefined();
});
