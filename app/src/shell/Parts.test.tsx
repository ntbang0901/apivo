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
  // React prints caught errors again, cluttering test output.
  vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => vi.restoreAllMocks());

test('when an attached part breaks only it disappears', () => {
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

test("when a feature's tab name breaks the tab list remains", () => {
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

test('when the file drop overlay breaks the window remains', () => {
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
