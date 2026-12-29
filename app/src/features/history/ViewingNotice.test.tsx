import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { ViewingNotice } from './ViewingNotice';
import { useViewings, view } from './viewing';

const TAB = 'dang-mo';

function show(item: string | null, exact = true, bodySaved = true) {
  render(<ViewingNotice id={TAB} />);
  const request = { ...sentOf(entryOf(1, { item })), exact };
  act(() => view(TAB, { request, bodySaved, report: reportOf('cu', 1) }, true));
}

beforeEach(() => {
  fakeEngine({ 'history.list': () => [] });
  useViewings.setState({}, true);
  const doc = blankRequest({ url: 'https://a.test/khac' });
  fillWorld([{ id: TAB, open: true, doc: { kind: 'request', ...doc } }]);
});

describe('the bar saying an older send is being viewed', () => {
  it('offers a button to another send when this send belongs to the same request', () => {
    show(TAB);
    expect(screen.getByRole('button', { name: 'Older send' })).toBeVisible();
    expect(screen.getByRole('button', { name: 'Restore request' })).toBeVisible();
  });

  it('a send belonging to no request draws no button to other sends', () => {
    show(null);
    expect(screen.getByText(/You're viewing the send at/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Older send' })).toBeNull();
  });

  it('shows the time of the result on screen, even just after resending an older send', () => {
    render(<ViewingNotice id={TAB} />);
    const [old, again] = [new Date(2024, 0, 2, 8, 15), new Date(2024, 0, 2, 16, 45)];
    const request = sentOf(entryOf(1, { item: TAB, at: old.getTime() }));
    const report = { ...reportOf('gui-lai', 2), at: again.getTime() };
    act(() => view(TAB, { request, bodySaved: true, report }, true));
    expect(screen.getByText(/04:45 PM/)).toBeVisible();
    expect(screen.queryByText(/08:15/)).toBeNull();
  });

  it('missing body or password is stated, and a masked version cannot be restored', () => {
    show(TAB, false, false);
    expect(screen.getByText(/body wasn't kept/)).toBeVisible();
    expect(
      screen.getByText(/Passwords typed directly in the request can't be read back/),
    ).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Restore request' })).toBeNull();
  });
});
