import { act, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { sendRequest, useSends } from '@/state/send';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Waiting } from './Waiting';

afterEach(() => useSends.setState({ sending: {}, reports: {} }));

it('đang đợi kho bí mật ngoài thì nói tên kho, xong mới tới lượt kết nối', async () => {
  const engine = fakeEngine({ 'request.send': () => new Promise(() => {}) });
  fillWorld([
    { id: 'a', doc: { kind: 'request', ...blankRequest({ url: 'https://api.test' }) }, open: true },
  ]);
  void sendRequest('a');
  await waitFor(() => expect(useSends.getState().sending.a).toBeDefined());
  const send = useSends.getState().sending.a?.send ?? '';
  render(<Waiting id="a" />);
  expect(screen.getByText('Đang chuẩn bị gửi…')).toBeVisible();

  const reading = (store: string, done: boolean) =>
    act(() => engine.emit({ type: 'readingStore', send, store, done }));
  reading('Vault công ty', false);
  reading('AWS', false);
  expect(screen.getByText('Đang lấy giá trị từ kho “Vault công ty”…')).toBeVisible();
  reading('Vault công ty', true);
  expect(screen.getByText('Đang lấy giá trị từ kho “AWS”…')).toBeVisible();
  reading('AWS', true);
  expect(screen.getByText('Đang chuẩn bị gửi…')).toBeVisible();
  act(() => engine.emit({ type: 'sending', send, connecting: 'api.test:443' }));
  expect(screen.getByText('Đang kết nối tới api.test:443…')).toBeVisible();
});
