import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { Log } from './Log';

test('a request that could not be sent records no send time', () => {
  const sent = { type: 'sent', source: 'request', method: 'GET', url: '', status: null } as const;
  render(<Log lines={[{ ...sent, error: 'két đang khóa', elapsed: -0 }]} />);
  expect(screen.getByText('Két đang khóa')).toBeTruthy();
  expect(screen.queryByText(/ ms$/)).toBeNull();
});
