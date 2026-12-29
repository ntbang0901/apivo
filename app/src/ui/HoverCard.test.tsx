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

test('Tab opens it, Esc closes it and it does not reopen by itself', async () => {
  card();
  await userEvent.tab();
  expect(await screen.findByRole('dialog', { name: 'Nói thêm' })).toBeVisible();
  await userEvent.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('a button taking the user elsewhere closes the card, which does not reopen', async () => {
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

test('buttons inside the card work', async () => {
  card();
  await userEvent.click(screen.getByRole('button', { name: '200' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Làm' }));
  expect(act).toHaveBeenCalledOnce();
});

test('clicking keeps it although the mouse left, clicking again closes', async () => {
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

test('hovering then leaving closes it', async () => {
  const user = userEvent.setup();
  card();
  await user.hover(screen.getByRole('button', { name: '200' }));
  expect(await screen.findByRole('dialog')).toBeVisible();
  await user.unhover(screen.getByRole('button', { name: '200' }));
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
});

test('Enter from the keyboard moves focus into the card, Esc returns to the button', async () => {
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

test('while moving by keyboard inside the card, the mouse passing the button does not close it', async () => {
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
