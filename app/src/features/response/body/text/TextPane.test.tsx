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

/** Hai phần, đọc từ phần ruột giả. */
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

test('gắn lại thì chữ, con trỏ và đoạn gập có ngay, không đọc lại', async () => {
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
  // Dòng chân khung nói đang đứng ở giá trị nào, nên phải được báo lại chỗ con trỏ.
  expect(onPlace).toHaveBeenCalledWith({ line: 2, column: 7 });
  expect(second.editor().state.doc.toString()).toBe(whole);
  expect(second.editor().state.selection.main.head).toBe(9);
  expect(folds(second.editor())).toEqual([[10, 22]]);
  expect(engine.paramsOf('response.part')).toHaveLength(2);
});

test('chưa ai đặt con trỏ thì dựng lại cũng không báo con trỏ đang ở đâu', async () => {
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

test('chữ đã bỏ khỏi bộ nhớ thì đọc lại rồi vẫn về đúng con trỏ và đoạn gập', async () => {
  const { engine, made, whole } = served('đọc lại');
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  first
    .editor()
    .dispatch({ selection: { anchor: 9 }, effects: foldEffect.of({ from: 10, to: 22 }) });
  first.unmount();

  // Khung dựng lại phải đổ đủ chừng này phần, kể cả phần người dùng bấm mới hiện.
  expect(pouredOf('đọc lại')).toBe(2);
  expect(pouredOf('chưa từng thấy')).toBe(0);
  const second = show(made());
  await waitFor(() => expect(second.ready).toHaveBeenCalled());
  expect(second.editor().state.doc.toString()).toBe(whole);
  expect(second.editor().state.selection.main.head).toBe(9);
  expect(folds(second.editor())).toEqual([[10, 22]]);
  expect(engine.paramsOf('response.part')).toHaveLength(4);
});

test('gỡ ra khi chữ chưa đọc lại xong thì chỗ đã nhớ vẫn còn', async () => {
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

test('chữ rất dài thì hiện phần đầu ngay rồi đổ tiếp, xong mới về chỗ cũ', async () => {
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

test('chữ phải đọc lại thì hiện ra một lần ở đúng chỗ cũ, không hiện đầu body trước', async () => {
  const { made, whole } = served('một lần');
  const first = show(made());
  await waitFor(() => expect(first.ready).toHaveBeenCalled());
  // Chỗ đang bôi đen cũng là chỗ khớp đang xem của ô tìm.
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

test('người dùng đã đặt con trỏ trong lúc chữ còn đang về thì không bị kéo lại chỗ cũ', async () => {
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
