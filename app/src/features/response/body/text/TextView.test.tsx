import type { EditorView } from '@codemirror/view';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef } from 'react';
import { expect, test, vi } from 'vitest';
import { useKept } from '@/editor/find/kept';
import type { ViewInfo } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../../tests/engine';
import { appSettings } from '../../../../../tests/world';
import { BodyText } from '../bodyText';
import { changeTools } from '../state';
import type { Body } from '../useBody';
import { type Answer, createResponder, type Question } from './reader';
import { TextView } from './TextView';

/** jsdom không có worker, nên trả lời ngay trên luồng của test. */
class NearWorker {
  onmessage: ((event: { data: Answer }) => void) | null = null;
  private readonly answer = createResponder();
  postMessage(question: Question) {
    const data = this.answer(question);
    queueMicrotask(() => this.onmessage?.({ data }));
  }
  terminate() {}
}

test('body dài đã được yêu cầu tô màu thì tab dựng lại vẫn tô, body khác thì hỏi lại', async () => {
  useSettings.setState(appSettings());
  fakeEngine({ 'response.part': () => '{}' });
  const show = (id: string) => {
    const view = { id, contentType: '', jsonFirst: false };
    const info = { kind: 'json', parts: 1, length: 30_000_000 } as ViewInfo;
    const text = BodyText.ofView(id, view, info);
    const body = { wanted: { view, xpath: null }, info, text, isFromView: false } as Body;
    return render(<TextView id="tab" body={body} view={createRef<EditorView | null>()} />);
  };
  const ask = () => screen.queryByRole('button', { name: 'Vẫn tô màu' });

  const first = show('một');
  await userEvent.click(screen.getByRole('button', { name: 'Vẫn tô màu' }));
  expect(ask()).toBeNull();
  first.unmount();

  const second = show('một');
  expect(ask()).toBeNull();
  second.unmount();
  show('hai');
  expect(ask()).not.toBeNull();
});

test('tab dựng lại lúc ô tìm đang mở thì vẫn đứng ở chỗ khớp cũ và vẫn tìm chữ cũ', async () => {
  vi.stubGlobal('Worker', NearWorker);
  useSettings.setState(appSettings());
  const json = JSON.stringify([{ tên: 'một' }, { tên: 'hai' }, { tên: 'ba' }], null, 2);
  fakeEngine({ 'response.part': () => json });
  const view = { id: 'tìm', contentType: '', jsonFirst: false };
  const info = { kind: 'json', parts: 1, length: json.length } as ViewInfo;
  const show = () => {
    const text = BodyText.ofView('tìm', view, info);
    const body = { wanted: { view, xpath: null }, info, text, isFromView: false } as Body;
    return render(<TextView id="tab" body={body} view={createRef<EditorView | null>()} />);
  };
  const count = () => screen.getByRole('search').querySelector('[role=status]')?.textContent;
  // Chỗ khớp là chữ `tên`, khác với chữ đang tìm.
  useKept.setState({ search: 't.n', regexp: true });
  changeTools('tab', { findOpen: true });
  const first = show();
  await waitFor(() => expect(count()).toBe('1/3'));
  await userEvent.click(screen.getByRole('button', { name: 'Chỗ khớp sau' }));
  expect(count()).toBe('2/3');
  first.unmount();

  show();
  await waitFor(() => expect(count()).toBe('2/3'));
  expect(useKept.getState()).toMatchObject({ search: 't.n', regexp: true });
  changeTools('tab', { findOpen: false });
  vi.unstubAllGlobals();
});
