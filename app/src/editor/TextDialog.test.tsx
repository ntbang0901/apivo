import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { JwtDialog } from './TextDialog';

const show = (payload: Record<string, unknown>) =>
  render(<JwtDialog jwt={{ header: { alg: 'HS256' }, payload }} onClose={() => {}} />);

it('nói JWT đã hết hạn từ lúc nào', () => {
  show({ exp: 1_700_000_000 });
  expect(screen.getByText('Hết hạn')).toBeInTheDocument();
  expect(screen.getByText('Đã hết hạn')).toBeInTheDocument();
});

it('thời điểm xa tới mức không viết ra được ngày thì vẫn xem được nội dung', () => {
  show({ exp: 8.9e15, iat: -1, sub: 'khách 🎉' });
  expect(screen.queryByText('Hết hạn')).toBeNull();
  expect(screen.getByText('Cấp lúc')).toBeInTheDocument();
  expect(screen.getByText(/khách 🎉/)).toBeInTheDocument();
});
