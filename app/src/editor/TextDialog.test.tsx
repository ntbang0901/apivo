import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { JwtDialog } from './TextDialog';

const show = (payload: Record<string, unknown>) =>
  render(<JwtDialog jwt={{ header: { alg: 'HS256' }, payload }} onClose={() => {}} />);

it('says since when the JWT has expired', () => {
  show({ exp: 1_700_000_000 });
  expect(screen.getByText('Expires')).toBeInTheDocument();
  expect(screen.getByText('Expired')).toBeInTheDocument();
});

it('a time too far off to write as a date still shows its content', () => {
  show({ exp: 8.9e15, iat: -1, sub: 'khách 🎉' });
  expect(screen.queryByText('Expires')).toBeNull();
  expect(screen.getByText('Issued at')).toBeInTheDocument();
  expect(screen.getByText(/khách 🎉/)).toBeInTheDocument();
});
