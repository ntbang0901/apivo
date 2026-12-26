import { render, screen } from '@testing-library/react';
import { beforeEach, expect, test } from 'vitest';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { Failed } from './Failed';

beforeEach(() => {
  fakeEngine();
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
});

test('header hỏng thì chỉ sang mục Headers, mã lỗi chỉ hiện một lần', () => {
  const code = 'ERR_INVALID_HTTP_TOKEN';
  const message = `tên header "X Y" không hợp lệ (${code})`;
  const error = { kind: 'header' as const, code, message, hint: null, barred: null };
  render(<Failed id="a" report={sendReport({ state: 'failed', response: null, error })} />);
  expect(screen.getByRole('button', { name: 'Mở Headers' })).toBeVisible();
  expect(screen.getByText('Tên header "X Y" không hợp lệ')).toBeVisible();
  expect(screen.getAllByText(new RegExp(code))).toHaveLength(1);
});
