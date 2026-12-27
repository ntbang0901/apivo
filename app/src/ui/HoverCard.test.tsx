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

test('nút đưa người dùng đi chỗ khác thì thẻ đóng, không tự mở lại', async () => {
  render(
    <HoverCard
      label="Nói thêm"
      content={(close) => (
        <button type="button" onClick={close}>
          Đi
        </button>
      )}
    >
      <button type="button">200</button>
    </HoverCard>,
  );
  const trigger = screen.getByRole('button', { name: '200' });
  await userEvent.tab();
  await userEvent.click(await screen.findByRole('button', { name: 'Đi' }));
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
  await expect.poll(() => document.activeElement).toBe(trigger);
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('nút trong thẻ bấm được', async () => {
  card();
  await userEvent.click(screen.getByRole('button', { name: '200' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Làm' }));
  expect(act).toHaveBeenCalledOnce();
});

test('bấm thì giữ lại dù chuột đã rời đi, bấm lần nữa thì đóng', async () => {
  const user = userEvent.setup();
  card();
  const trigger = screen.getByRole('button', { name: '200' });
  await user.hover(trigger);
  expect(await screen.findByRole('dialog')).toBeVisible();
  await user.click(trigger);
  await user.unhover(trigger);
  await new Promise((done) => setTimeout(done, 400));
  expect(screen.getByRole('dialog')).toBeVisible();
  await user.click(trigger);
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
});

test('rê rồi rời đi thì đóng', async () => {
  const user = userEvent.setup();
  card();
  await user.hover(screen.getByRole('button', { name: '200' }));
  expect(await screen.findByRole('dialog')).toBeVisible();
  await user.unhover(screen.getByRole('button', { name: '200' }));
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
});

test('Enter từ bàn phím đưa con trỏ vào trong thẻ, Esc về lại nút', async () => {
  const user = userEvent.setup();
  card();
  const trigger = screen.getByRole('button', { name: '200' });
  await user.tab();
  await screen.findByRole('dialog');
  await user.keyboard('{Enter}');
  await expect.poll(() => document.activeElement?.textContent).toBe('Làm');
  await user.keyboard('{Escape}');
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(trigger);
});

test('đang đi phím trong thẻ thì chuột lướt qua nút không đóng thẻ', async () => {
  const user = userEvent.setup();
  card();
  const trigger = screen.getByRole('button', { name: '200' });
  await user.tab();
  await screen.findByRole('dialog');
  await user.tab();
  const inside = screen.getByRole('button', { name: 'Làm' });
  await expect.poll(() => document.activeElement).toBe(inside);
  await user.hover(trigger);
  await user.unhover(trigger);
  await new Promise((done) => setTimeout(done, 400));
  expect(inside).toHaveFocus();
});
