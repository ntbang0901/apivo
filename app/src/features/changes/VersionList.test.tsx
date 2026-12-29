import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { VersionItem, VersionView } from '@/engine/api';
import { VersionList } from './VersionList';

it('an unnamed item still shows in the change history', () => {
  const item: VersionItem = {
    item: 'r',
    name: '',
    kind: 'request',
    action: 'created',
    parts: [],
  };
  const version = { reference: 'local:1', at: 1, author: null, title: null, items: [item] };
  render(<VersionList versions={[version]} onOpen={() => {}} />);
  expect(screen.getByRole('button', { name: /Untitled/ })).toBeVisible();
});

it('an import of thousands of items is drawn in pieces', async () => {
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
  await userEvent.click(screen.getByRole('button', { name: /Show 4980 more/ }));
  await userEvent.click(screen.getByRole('button', { name: /Request 39$/ }));
  expect(onOpen).toHaveBeenCalledWith(version, items[39]);
});
