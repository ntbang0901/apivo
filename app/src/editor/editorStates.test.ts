import { history, historyField } from '@codemirror/commands';
import { EditorState, Text } from '@codemirror/state';
import { beforeEach, expect, test, vi } from 'vitest';
import { useTabs } from '@/state/tabs';
import { type Saved, savedState, saveState } from './editorStates';

const MB = 1024 * 1024;

const saved = (length: number) =>
  ({
    doc: Text.of(['x'.repeat(length)]),
    history: { done: [], undone: [] } as unknown,
  }) as Saved;

function open(...ids: string[]) {
  const tabs = ids.map((id) => ({ id: `item:${id}`, data: { type: 'item', id } }));
  useTabs.setState({ model: { version: 1, root: { type: 'tabset', id: 'main', tabs } } });
}

beforeEach(() => {
  vi.useFakeTimers();
  open();
});

test('large editors are not remembered past the limit, and the one just left always is', () => {
  saveState('ws a body', saved(5 * MB));
  saveState('ws b body', saved(10));
  saveState('ws c body', saved(5 * MB));
  expect(savedState('ws a body')).toBeUndefined();
  expect(savedState('ws b body')).toBeDefined();
  expect(savedState('ws c body')).toBeDefined();
  saveState('ws d body', saved(20 * MB));
  expect(savedState('ws d body')).toBeDefined();
});

test('closing a tab drops its large text and keeps small text so reopening can still undo', () => {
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

test('deleted text that can be undone counts towards the weight', () => {
  const erased = () => {
    const { state } = EditorState.create({
      doc: 'x'.repeat(5 * MB),
      extensions: history(),
    }).update({ changes: { from: 0, to: 5 * MB } });
    return { doc: state.doc, history: state.field(historyField) as unknown } as Saved;
  };
  saveState('ws g body', erased());
  saveState('ws h body', erased());
  expect(savedState('ws g body')).toBeUndefined();
  expect(savedState('ws h body')).toBeDefined();
});
