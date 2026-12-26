import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { Parts } from './Parts';
import { register } from './registry';

function Broken(): never {
  throw new TypeError('không vẽ được');
}

beforeEach(() => {
  fakeEngine();
  // React in lại lỗi đã đón được, làm rối kết quả test.
  vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => vi.restoreAllMocks());

test('một phần gắn vào bị hỏng thì chỉ nó biến mất', () => {
  register({
    id: 'thử phần gắn vào',
    responseTools: [
      { id: 'hỏng', order: 1, component: Broken },
      { id: 'lành', order: 2, component: ({ id }) => <p>Nút của {id}</p> },
    ],
  });
  render(<Parts of="responseTools" id="a" />);
  expect(screen.getByText('Nút của a')).toBeVisible();
});
