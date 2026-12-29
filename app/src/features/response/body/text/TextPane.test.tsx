import { foldEffect, foldState } from '@codemirror/language';
import type { EditorView } from '@codemirror/view';
import { render, waitFor } from '@testing-library/react';
import { createRef } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import type { ViewInfo } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../../tests/engine';
import { appSettings } from '../../../../../tests/world';
import { BodyText } from '../bodyText';
import { type Place, pouredOf, TextPane } from './TextPane';

beforeEach(() => useSettings.setState(appSettings()));

const view = { id: 'a', contentType: '', jsonFirst: false };

function show(text: BodyText, onPlace: (place: Place) => void = () => {}) {
  const ref = createRef<EditorView | null>();
  const ready = vi.fn();
  const shown = render(
    <TextPane
      label="Body"
      text={text}
      shown={64}
      language="json"
      wrap={false}
      onPlace={onPlace}
      onLink={() => {}}
      onReady={ready}
      ref={ref}
    />,
  );
  const editor = () => ref.current as EditorView;
  return { ...shown, ready, editor };
}

const folds = (editor: EditorView) => {
  const found: [number, number][] = [];
  editor.state.field(foldState, false)?.between(0, editor.state.doc.length, (from, to) => {
    found.push([from, to]);
  });
  return found;
};

/** Two parts, read from the fake engine. */
function served(key: string) {
  const parts = ['{\n  "mã": [\n    1,\n', '    2\n  ]\n}'];
  const engine = fakeEngine({ 'response.part': ({ index }) => parts[index] ?? '' });
  const made = () => BodyText.ofView(key, view, { parts: 2, length: 27 } as ViewInfo);
  return { engine, made, whole: parts.join('') };
}

test('body chỉ có dấu cách làm đẹp ra chữ rỗng, không có phần nào để đọc', async () => {
  const engine = fakeEngine();
  const text = BodyText.ofView('rỗng', view, { parts: 0, length: 0 } as ViewInfo);
  const { ready } = show(text);
  await waitFor(() => expect(ready).toHaveBeenCalled());
  expect(engine.paramsOf('response.part')).toEqual([]);
});

test('reattaching has the text, cursor and folds at once, without reading again', async () => {
  const { engine, made, whole } = served('gắn lại');
  const text = made();
  const first = show(text);
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first
    .editor()
    .dispatch({ selection: { anchor: 9 }, effects: foldEffect.of({ from: 10, to: 22 }) });
  first.unmount();

  const onPlace = vi.fn();
  const second = show(text, onPlace);
  // The foot of the pane says which value the cursor is on, so it has to be told the position again.
  expect(onPlace).toHaveBeenCalledWith({ line: 2, column: 7 });
  expect(second.editor().state.doc.toString()).toBe(whole);
  expect(second.editor().state.selection.main.head).toBe(9);
  expect(folds(second.editor())).toEqual([[10, 22]]);
  expect(engine.paramsOf('response.part')).toHaveLength(2);
});

test('when nobody placed a cursor a rebuild does not report a position either', async () => {
  const { made } = served('chỉ đọc');
  const text = made();
  const first = show(text);
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first.unmount();
  for (const again of [text, made()]) {
    const onPlace = vi.fn();
    const next = show(again, onPlace);
    await waitFor(() => expect(next.ready).toHaveBeenCalled());
    expect(onPlace).not.toHaveBeenCalled();
    next.unmount();
  }
});

test('text dropped from memory is read again and still returns to the cursor and folds', async () => {
  const { engine, made, whole } = served('đọc lại');
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first
    .editor()
    .dispatch({ selection: { anchor: 9 }, effects: foldEffect.of({ from: 10, to: 22 }) });
  first.unmount();

  // A rebuilt pane has to pour back this many parts, including those the user revealed.
  expect(pouredOf('đọc lại')).toBe(2);
  expect(pouredOf('chưa từng thấy')).toBe(0);
  const second = show(made());
  await waitFor(() => expect(second.ready).toHaveBeenCalled());
  expect(second.editor().state.doc.toString()).toBe(whole);
  expect(second.editor().state.selection.main.head).toBe(9);
  expect(folds(second.editor())).toEqual([[10, 22]]);
  expect(engine.paramsOf('response.part')).toHaveLength(4);
});

test('removing the pane before the text is read again keeps the remembered place', async () => {
  const { made } = served('gỡ giữa chừng');
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first.editor().dispatch({ selection: { anchor: 9 } });
  first.unmount();

  show(made()).unmount();

  const third = show(made());
  await waitFor(() => expect(third.ready).toHaveBeenCalled());
  expect(third.editor().state.selection.main.head).toBe(9);
});

test('very long text shows its start at once, pours the rest, then returns to the old place', async () => {
  const parts = ['{\n"a": 1,\n', `"b": "${'x'.repeat(13 * 1024 * 1024)}"\n}`];
  fakeEngine({ 'response.part': ({ index }) => parts[index] ?? '' });
  const length = parts.join('').length;
  const text = BodyText.ofView('dài', view, { parts: 2, length } as ViewInfo);
  const first = show(text);
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first.editor().dispatch({ selection: { anchor: length } });
  first.unmount();

  const second = show(text);
  expect(second.editor().state.doc.toString()).toBe(parts[0]);
  await waitFor(() => expect(second.ready).toHaveBeenCalled());
  expect(second.editor().state.selection.main.head).toBe(length);
});

test('text that must be read again appears once at the old place, without showing the top first', async () => {
  const { made, whole } = served('một lần');
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  // The selection is also the current match of the find bar.
  first.editor().dispatch({ selection: { anchor: 5, head: 7 } });
  first.unmount();

  const second = show(made());
  const seen = new Set<string>();
  await waitFor(() => {
    seen.add(second.editor().state.doc.toString());
    expect(second.ready).toHaveBeenCalled();
  });
  expect(seen).toEqual(new Set(['', whole]));
  const { anchor, head } = second.editor().state.selection.main;
  expect([anchor, head]).toEqual([5, 7]);
});

test('a user who placed the cursor while text was arriving is not pulled back', async () => {
  const parts = ['{\n"a": 1,\n', `"b": "${'x'.repeat(13 * 1024 * 1024)}"\n}`];
  const length = parts.join('').length;
  const made = () => BodyText.ofView('đang đọc', view, { parts: 2, length } as ViewInfo);
  fakeEngine({ 'response.part': ({ index }) => parts[index] ?? '' });
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first.editor().dispatch({ selection: { anchor: 9 } });
  first.unmount();

  const second = show(made());
  await waitFor(() => expect(second.editor().state.doc.length).toBeGreaterThan(0));
  second.editor().dispatch({ selection: { anchor: 2 } });
  await waitFor(() => expect(second.ready).toHaveBeenCalled());
  expect(second.editor().state.selection.main.head).toBe(2);
});
