import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { DataPage } from './DataPage';

test('xóa trống số ngày rồi rời ô thì ô hiện lại số đang dùng', async () => {
  fakeEngine();
  fillWorld([], { trashDays: 30 });
  render(<DataPage />);
  const days = screen.getByRole('textbox', { name: 'Giữ trong bao lâu' });
  await userEvent.clear(days);
  expect(days).toHaveValue('');
  await userEvent.tab();
  expect(days).toHaveValue('30');
  await userEvent.clear(days);
  await userEvent.type(days, '7');
  expect(useSettings.getState().trashDays).toBe(7);
});
