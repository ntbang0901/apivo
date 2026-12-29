import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { FileNotes } from './FileNotes';

const notes = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ place: '', text: `chỗ ${index}` }));

test('with many notes the first few lines show, pressing shows all', async () => {
  render(<FileNotes notes={notes(40)} unlisted={0} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(5);
  await userEvent.click(screen.getByRole('button', { name: 'Show 35 more' }));
  expect(screen.getAllByRole('listitem')).toHaveLength(40);
  expect(screen.queryByRole('button')).toBeNull();
});

test('notes dropped for being too many are mentioned at the end of the fully opened list', async () => {
  render(<FileNotes notes={notes(10)} unlisted={3} />);
  await userEvent.click(screen.getByRole('button'));
  expect(screen.getByText('3 more notes not listed here')).toBeVisible();
});

test('with only one line left over it just shows it', () => {
  render(<FileNotes notes={notes(6)} unlisted={0} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(6);
});
