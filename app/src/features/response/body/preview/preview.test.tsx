import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { ContentKind, ViewInfo } from '@/engine/api';
import { fakeEngine } from '../../../../../tests/engine';
import { hasLongNumber, OpenedValue } from '../../../parts/table/OpenedValue';
import { EventsView } from './EventsView';
import { Preview } from './Preview';
import { TableView } from './TableView';

const view = { id: 'a', contentType: '', jsonFirst: false };

test('only long numbers outside strings count as prone to rounding', () => {
  expect(hasLongNumber('{"id":12345678901234567890}')).toBe(true);
  expect(hasLongNumber('{"tổng":0.12345678901234567}')).toBe(true);
  expect(hasLongNumber('{"ts":"1700000000.123456","a\\"":"12345678901234567890"}')).toBe(false);
});

test('an object with long numbers is indented with the numbers intact, numbers in strings still view as a tree', async () => {
  const engine = fakeEngine({ 'text.format': () => '{\n  "id": 12345678901234567890\n}' });
  const { rerender } = render(<OpenedValue text='{"id":12345678901234567890}' />);
  await waitFor(() =>
    expect(screen.getByText(/^{\s+"id": 12345678901234567890\s+}$/)).toBeVisible(),
  );
  rerender(<OpenedValue text='{"ts":"1700000000.123456"}' />);
  expect(screen.getByRole('button', { name: '1 field' })).toBeVisible();
  expect(engine.paramsOf('text.format')).toHaveLength(1);
});

test('a failed table or event list read has a retry button', async () => {
  let isLost = true;
  const answer = <T,>(value: T) => {
    if (isLost) throw new Error('mất liên lạc');
    return value;
  };
  fakeEngine({
    'response.table': () => answer({ columns: ['mã'], rows: 0, found: 0, page: [] }),
    'response.events': () => answer({ total: 0, found: 0, kinds: [], page: [] }),
  });
  for (const [shown, after] of [
    [<TableView key="bảng" view={view} />, 'This table has no rows'],
    [<EventsView key="sự kiện" view={view} />, 'No events'],
  ] as const) {
    isLost = true;
    const { unmount } = render(shown);
    const retry = await screen.findByRole('button', { name: 'Try again' });
    isLost = false;
    await userEvent.click(retry);
    expect(await screen.findByText(after)).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
    unmount();
  }
});

test('audio and video that cannot play say so instead of leaving an empty player', () => {
  fakeEngine();
  for (const kind of ['audio', 'video'] satisfies ContentKind[]) {
    const info = { kind, charset: '', svg: false } as ViewInfo;
    const { container, unmount } = render(<Preview view={view} info={info} />);
    fireEvent.error(container.querySelector(kind) as HTMLElement);
    expect(screen.getByText("This content can't be played")).toBeVisible();
    unmount();
  }
});

test('only receiving part of a video says so instead of leaving a black box', () => {
  fakeEngine();
  for (const [piece, words] of [
    ['opening', 'This response is only the start of the file'],
    ['middle', 'This response is only a middle part of the file'],
  ] as const) {
    const info = { kind: 'video', charset: '', svg: false, piece } as ViewInfo;
    const { container, unmount } = render(<Preview view={view} info={info} />);
    expect(screen.getByText(words)).toBeVisible();
    expect(container.querySelector('video')).toBeNull();
    unmount();
  }
});
