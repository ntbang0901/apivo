import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { HoverCard } from './HoverCard';

const act = vi.fn();
const card = () =>
  render(
    <HoverCard
      label="Nói thêm"
      content={
        <button type="button" onClick={act}>
          Làm
        </button>
      }
    >
      <button type="button">200</button>
    </HoverCard>,
  );

test('phím Tab đi tới là mở, Esc là đóng và không tự mở lại', async () => {
  card();
  await userEvent.tab();
  expect(await screen.findByRole('dialog', { name: 'Nói thêm' })).toBeVisible();
  await userEvent.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('nút trong thẻ bấm được', async () => {
  card();
  await userEvent.click(screen.getByRole('button', { name: '200' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Làm' }));
  expect(act).toHaveBeenCalledOnce();
});
