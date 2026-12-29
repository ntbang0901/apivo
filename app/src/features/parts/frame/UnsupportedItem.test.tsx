import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { register } from '@/shell/registry';
import { fakeEngine } from '../../../../tests/engine';
import { socket } from '../../../../tests/kinds';
import { fillWorld } from '../../../../tests/world';
import { FEATURES } from '../..';
import { UnsupportedItem } from './UnsupportedItem';

register(...FEATURES);

it('a file the app cannot edit yet shows its name, address, an honest note and a button to reveal it', async () => {
  const doc = socket({ name: 'Phòng chat', url: 'wss://a.test/phòng' });
  const view = { id: 'chat', kind: 'websocket' as const, ancestors: [], revision: '1' };
  fakeEngine({ 'item.read': () => ({ ...view, doc, path: '/nha/ws/Phòng chat.yaml' }) });
  fillWorld([{ id: 'chat', doc, open: true }]);
  const reveal = vi.spyOn(platform, 'reveal').mockResolvedValue();
  render(<UnsupportedItem id="chat" />);
  expect(screen.getByText('WS')).toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: 'Item name' })).toHaveValue('Phòng chat');
  expect(screen.getByRole('textbox', { name: 'URL' })).toHaveValue('wss://a.test/phòng');
  expect(screen.getByText("This version of the app can't edit WebSocket yet.")).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Show file' }));
  expect(reveal).toHaveBeenCalledWith('/nha/ws/Phòng chat.yaml');
});
