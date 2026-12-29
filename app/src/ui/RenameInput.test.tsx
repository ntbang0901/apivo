import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { RenameInput } from './RenameInput';

function open() {
  const onDone = vi.fn();
  render(
    <>
      <div role="tree" tabIndex={0}>
        <RenameInput name="Cũ" onDone={onDone} />
      </div>
      <button type="button">Chỗ khác</button>
    </>,
  );
  return onDone;
}

test.each(['{Enter}', '{Escape}'])(
  'finishing by %s returns the keyboard to the list',
  async (key) => {
    const onDone = open();
    await userEvent.keyboard(`Mới${key}`);
    expect(onDone).toHaveBeenCalledExactlyOnceWith(key === '{Enter}' ? 'Mới' : null);
    expect(screen.getByRole('tree')).toHaveFocus();
  },
);

test('clicking elsewhere accepts the name, and that place keeps the keyboard', async () => {
  const onDone = open();
  await userEvent.keyboard('Mới');
  await userEvent.click(screen.getByRole('button', { name: 'Chỗ khác' }));
  expect(onDone).toHaveBeenCalledExactlyOnceWith('Mới');
  expect(screen.getByRole('button', { name: 'Chỗ khác' })).toHaveFocus();
});
