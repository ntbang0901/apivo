import { render, screen } from '@testing-library/react';
import { beforeEach, expect, test, vi } from 'vitest';
import { register } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { Failed } from './Failed';

beforeEach(() => {
  fakeEngine();
  fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
});

test('what to do to fix comes before the send again button', () => {
  const run = vi.fn();
  register({
    id: 'test',
    sendFixes: [
      {
        id: 'test',
        order: 1,
        steps: (_, { error }) =>
          error?.kind === 'loginNeeded' ? [{ label: 'Đăng nhập', primary: true, run }] : [],
      },
    ],
  });
  const error = {
    kind: 'loginNeeded' as const,
    code: 'NOT_SENT',
    message: 'cần',
    hint: null,
    barred: null,
    keystore: null,
  };
  render(<Failed id="a" report={sendReport({ state: 'notSent', response: null, error })} />);
  const [first, second] = screen.getAllByRole('button');
  expect(first).toHaveTextContent('Đăng nhập');
  expect(second).toHaveTextContent('Send again');
  first?.click();
  expect(run).toHaveBeenCalledOnce();
});

test('a broken header points to the Headers section, and the error code shows once', () => {
  const code = 'ERR_INVALID_HTTP_TOKEN';
  const message = `tên header "X Y" không hợp lệ (${code})`;
  const error = {
    kind: 'header' as const,
    code,
    message,
    hint: null,
    barred: null,
    keystore: null,
  };
  render(<Failed id="a" report={sendReport({ state: 'failed', response: null, error })} />);
  expect(screen.getByRole('button', { name: 'Open Headers' })).toBeVisible();
  expect(screen.getByText('Tên header "X Y" không hợp lệ')).toBeVisible();
  expect(screen.getAllByText(new RegExp(code))).toHaveLength(1);
});
