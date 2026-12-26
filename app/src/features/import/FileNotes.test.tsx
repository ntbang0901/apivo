import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { FileNotes } from './FileNotes';

const notes = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ place: '', text: `chỗ ${index}` }));

test('nhiều lời chú thì hiện vài dòng đầu, bấm mới hiện hết', async () => {
  render(<FileNotes notes={notes(40)} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(5);
  await userEvent.click(screen.getByRole('button', { name: 'Xem thêm 35 chỗ' }));
  expect(screen.getAllByRole('listitem')).toHaveLength(40);
  expect(screen.queryByRole('button')).toBeNull();
});

test('chỉ dư một dòng thì hiện luôn', () => {
  render(<FileNotes notes={notes(6)} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(6);
});
