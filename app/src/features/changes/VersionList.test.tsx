import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { VersionItem, VersionView } from '@/engine/api';
import { VersionList } from './VersionList';

it('mục chưa đặt tên vẫn thấy được trong lịch sử thay đổi', () => {
  const item: VersionItem = {
    item: 'r',
    name: '',
    kind: 'request',
    action: 'created',
    parts: [],
  };
  const version = { reference: 'local:1', at: 1, author: null, title: null, items: [item] };
  render(<VersionList versions={[version]} onOpen={() => {}} />);
  expect(screen.getByRole('button', { name: /Chưa đặt tên/ })).toBeVisible();
});

it('một lần nhập hàng nghìn mục thì vẽ từng khúc', async () => {
  const items: VersionItem[] = Array.from({ length: 5000 }, (_, at) => ({
    item: `r${at}`,
    name: `Request ${at}`,
    kind: 'request',
    method: 'GET',
    action: 'created',
    parts: [],
  }));
  const version: VersionView = { reference: 'local:1', at: 1, author: null, title: null, items };
  const onOpen = vi.fn();
  render(<VersionList versions={[version]} onOpen={onOpen} />);
  expect(screen.getAllByRole('listitem').length).toBeLessThan(30);
  await userEvent.click(screen.getByRole('button', { name: /Xem thêm 4980 mục/ }));
  await userEvent.click(screen.getByRole('button', { name: /Request 39$/ }));
  expect(onOpen).toHaveBeenCalledWith(version, items[39]);
});
