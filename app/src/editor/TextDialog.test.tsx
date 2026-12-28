import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { JwtDialog } from './TextDialog';

const show = (payload: Record<string, unknown>) =>
  render(<JwtDialog jwt={{ header: { alg: 'HS256' }, payload }} onClose={() => {}} />);

it('nói JWT đã hết hạn từ lúc nào', () => {
  show({ exp: 1_700_000_000 });
  expect(screen.getByText('Expires')).toBeInTheDocument();
  expect(screen.getByText('Expired')).toBeInTheDocument();
});

it('thời điểm xa tới mức không viết ra được ngày thì vẫn xem được nội dung', () => {
  show({ exp: 8.9e15, iat: -1, sub: 'khách 🎉' });
  expect(screen.queryByText('Expires')).toBeNull();
  expect(screen.getByText('Issued at')).toBeInTheDocument();
  expect(screen.getByText(/khách 🎉/)).toBeInTheDocument();
});
