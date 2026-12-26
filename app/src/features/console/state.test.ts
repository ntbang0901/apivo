import { expect, test, vi } from 'vitest';
import type { ConsoleEntry } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { textOf } from './entries';
import { useConsole } from './state';

const printed = (id: number, text: string, masked: string | null = null): ConsoleEntry => ({
  id,
  at: 0,
  send: 'lan-1',
  item: null,
  name: 'Đăng nhập',
  body: { type: 'log', level: 'log', values: [text], masked: masked === null ? null : [masked] },
});
const shown = () => useConsole.getState().entries.map(textOf);

test('dòng đã hiện mà app gửi lại thì thay đúng chỗ, không thêm dòng mới', async () => {
  const engine = fakeEngine();
  engine.emit({ type: 'console', entries: [printed(1, 'một'), printed(2, 'rat-kin')] });
  await vi.waitFor(() => expect(shown()).toEqual(['một', 'rat-kin']));
  engine.emit({ type: 'console', entries: [printed(3, 'rat-kin')] });
  const masked = [printed(2, 'rat-kin', '****'), printed(3, 'rat-kin', '****')];
  engine.emit({ type: 'console', entries: masked });
  await vi.waitFor(() => expect(shown()).toEqual(['một', '****', '****']));
});
