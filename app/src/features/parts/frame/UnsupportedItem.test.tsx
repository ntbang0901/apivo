import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { ItemIcon } from '@/shell/ItemIcon';
import { editorFor, register } from '@/shell/registry';
import { fakeEngine } from '../../../../tests/engine';
import { socket } from '../../../../tests/kinds';
import { fillWorld } from '../../../../tests/world';
import { FEATURES } from '../..';

register(...FEATURES);

it('mở một file WebSocket thì thấy tên, địa chỉ, lời nói thật và nút hiện file', async () => {
  const doc = socket({ name: 'Phòng chat', url: 'wss://a.test/phòng' });
  const view = { id: 'chat', kind: 'websocket' as const, ancestors: [], revision: '1' };
  fakeEngine({ 'item.read': () => ({ ...view, doc, path: '/nha/ws/Phòng chat.yaml' }) });
  fillWorld([{ id: 'chat', doc, open: true }]);
  const reveal = vi.spyOn(platform, 'reveal').mockResolvedValue();
  const Editor = editorFor('websocket');
  if (!Editor) throw new Error('chưa có khung cho file WebSocket');
  render(
    <>
      <ItemIcon node={{ id: 'chat', kind: 'websocket', method: null, color: null }} />
      <Editor id="chat" />
    </>,
  );
  expect(screen.getByText('WS')).toBeInTheDocument();
  expect(screen.getByRole('textbox', { name: 'Tên mục' })).toHaveValue('Phòng chat');
  expect(screen.getByRole('textbox', { name: 'Địa chỉ' })).toHaveValue('wss://a.test/phòng');
  expect(screen.getByText('Bản app này chưa soạn được WebSocket.')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Hiện file' }));
  expect(reveal).toHaveBeenCalledWith('/nha/ws/Phòng chat.yaml');
});
