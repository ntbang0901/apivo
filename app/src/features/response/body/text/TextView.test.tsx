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

/** jsdom has no workers, so the answer comes on the test's own thread. */
class NearWorker {
  onmessage: ((event: { data: Answer }) => void) | null = null;
  private readonly answer = createResponder();
  postMessage(question: Question) {
    const data = this.answer(question);
    queueMicrotask(() => this.onmessage?.({ data }));
  }
  terminate() {}
}

test('a long body asked to be colored stays colored in a rebuilt tab, and another body asks again', async () => {
  useSettings.setState(appSettings());
  fakeEngine({ 'response.part': () => '{}' });
  const show = (id: string) => {
    const view = { id, contentType: '', jsonFirst: false };
    const info = { kind: 'json', parts: 1, length: 30_000_000 } as ViewInfo;
    const text = BodyText.ofView(id, view, info);
    const body = { wanted: { view, xpath: null }, info, text, isFromView: false } as Body;
    return render(<TextView id="tab" body={body} view={createRef<EditorView | null>()} />);
  };
  const ask = () => screen.queryByRole('button', { name: 'Color anyway' });

  const first = show('một');
  await userEvent.click(screen.getByRole('button', { name: 'Color anyway' }));
  expect(ask()).toBeNull();
  first.unmount();

  const second = show('một');
  expect(ask()).toBeNull();
  second.unmount();
  show('hai');
  expect(ask()).not.toBeNull();
});

test('a tab rebuilt with the find bar open stays on the old match with the old search term', async () => {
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
  // The match is the word `tên`, which differs from the search term.
  useKept.setState({ search: 't.n', regexp: true });
  changeTools('tab', { findOpen: true });
  const first = show();
  await waitFor(() => expect(count()).toBe('1/3'));
  await userEvent.click(screen.getByRole('button', { name: 'Next match' }));
  expect(count()).toBe('2/3');
  first.unmount();

  show();
  await waitFor(() => expect(count()).toBe('2/3'));
  expect(useKept.getState()).toMatchObject({ search: 't.n', regexp: true });
  changeTools('tab', { findOpen: false });
  vi.unstubAllGlobals();
});
