import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { FileNotes } from './FileNotes';

const notes = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ place: '', text: `chỗ ${index}` }));

test('nhiều lời chú thì hiện vài dòng đầu, bấm mới hiện hết', async () => {
  render(<FileNotes notes={notes(40)} unlisted={0} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(5);
  await userEvent.click(screen.getByRole('button', { name: 'Xem thêm 35 chỗ' }));
  expect(screen.getAllByRole('listitem')).toHaveLength(40);
  expect(screen.queryByRole('button')).toBeNull();
});

test('lời chú bị bỏ vì quá nhiều được nói ở cuối danh sách đã mở hết', async () => {
  render(<FileNotes notes={notes(10)} unlisted={3} />);
  await userEvent.click(screen.getByRole('button'));
  expect(screen.getByText('Còn 3 lời chú nữa không hiện ở đây')).toBeVisible();
});

test('chỉ dư một dòng thì hiện luôn', () => {
  render(<FileNotes notes={notes(6)} unlisted={0} />);
  expect(screen.getAllByRole('listitem')).toHaveLength(6);
});
