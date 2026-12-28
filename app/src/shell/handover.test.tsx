import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { handOver, holdField, takeOver } from './handover';

function Tab({ id }: { id: string }) {
  return (
    <div data-item={id} data-testid={id}>
      <input aria-label="Key" defaultValue="one" />
      <input aria-label="Key" defaultValue="page number" />
      <button type="button">Gửi</button>
    </div>
  );
}

const keys = () => screen.getAllByRole<HTMLInputElement>('textbox', { name: 'Key' });

it('the same field of the new tab gets the keyboard, with the caret where it was', () => {
  const { rerender } = render(<Tab key="a" id="draft" />);
  keys()[1]?.focus();
  keys()[1]?.setSelectionRange(2, 5);
  holdField('draft');
  handOver('draft', 'saved');
  rerender(<Tab key="b" id="saved" />);
  expect(document.body).toHaveFocus();
  takeOver('saved', screen.getByTestId('saved'));
  expect(keys()[1]).toHaveFocus();
  expect([keys()[1]?.selectionStart, keys()[1]?.selectionEnd]).toEqual([2, 5]);
});

it('another tab, or a user who already moved on, is left alone', () => {
  const { rerender } = render(<Tab key="a" id="draft" />);
  keys()[0]?.focus();
  holdField('draft');
  handOver('draft', 'saved');
  rerender(<Tab key="b" id="other" />);
  takeOver('other', screen.getByTestId('other'));
  expect(document.body).toHaveFocus();
  rerender(<Tab key="c" id="saved" />);
  screen.getByRole('button', { name: 'Gửi' }).focus();
  takeOver('saved', screen.getByTestId('saved'));
  expect(screen.getByRole('button', { name: 'Gửi' })).toHaveFocus();
});
