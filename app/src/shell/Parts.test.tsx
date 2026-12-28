import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { fakeEngine } from '../../tests/engine';
import { DropOverlay } from './DropOverlay';
import { useFileDrag } from './drops';
import { Parts } from './Parts';
import { register } from './registry';
import { TabRow } from './TabRow';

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

test('tên tab do tính năng vẽ bị hỏng thì danh sách tab vẫn còn', () => {
  register({
    id: 'thử tên tab',
    tabs: [{ type: 'tab hỏng', component: () => null, label: Broken, name: () => 'Kho hỏng' }],
  });
  const none = () => {};
  render(
    <TabRow
      id="dong"
      tab={{ type: 'tab hỏng', id: 'x' }}
      current={false}
      onPoint={none}
      onChoose={none}
      onClose={none}
    />,
  );
  expect(screen.getByRole('button', { name: 'Close tab Kho hỏng' })).toBeVisible();
});

test('lớp phủ lúc kéo file bị hỏng thì cửa sổ vẫn còn', () => {
  const taker = { id: 'hỏng', order: 1, accepts: () => true, overlay: Broken, take: () => null };
  useFileDrag.setState({ taker });
  render(
    <>
      <DropOverlay />
      <p>Cửa sổ</p>
    </>,
  );
  expect(screen.getByText('Cửa sổ')).toBeVisible();
  useFileDrag.setState({ taker: null });
});
