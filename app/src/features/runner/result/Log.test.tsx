import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { Log } from './Log';

test('request chưa gửi được thì không ghi thời gian gửi', () => {
  const sent = { type: 'sent', source: 'request', method: 'GET', url: '', status: null } as const;
  render(<Log lines={[{ ...sent, error: 'két đang khóa', elapsed: -0 }]} />);
  expect(screen.getByText('The vault is locked')).toBeTruthy();
  expect(screen.queryByText(/ ms$/)).toBeNull();
});
