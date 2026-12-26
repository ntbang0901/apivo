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

describe('dải báo đang xem lần gửi cũ', () => {
  it('có nút sang lần khác khi lần gửi là của chính request này', () => {
    show(TAB);
    expect(screen.getByRole('button', { name: 'Lần gửi cũ hơn' })).toBeVisible();
    expect(screen.getByRole('button', { name: 'Khôi phục request' })).toBeVisible();
  });

  it('lần gửi không thuộc request nào thì không vẽ nút sang lần khác', () => {
    show(null);
    expect(screen.getByText(/Bạn đang xem lần gửi lúc/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Lần gửi cũ hơn' })).toBeNull();
  });

  it('ghi giờ của chính kết quả đang hiện, kể cả khi vừa gửi lại một lần gửi cũ', () => {
    render(<ViewingNotice id={TAB} />);
    const [old, again] = [new Date(2024, 0, 2, 8, 15), new Date(2024, 0, 2, 16, 45)];
    const request = sentOf(entryOf(1, { item: TAB, at: old.getTime() }));
    const report = { ...reportOf('gui-lai', 2), at: again.getTime() };
    act(() => view(TAB, { request, bodySaved: true, report }, true));
    expect(screen.getByText(/16:45/)).toBeVisible();
    expect(screen.queryByText(/08:15/)).toBeNull();
  });

  it('thiếu body hay mật khẩu thì nói rõ, và không cho khôi phục bản đã bị che', () => {
    show(TAB, false, false);
    expect(screen.getByText(/Body của lần này không được giữ lại/)).toBeVisible();
    expect(screen.getByText(/Mật khẩu gõ thẳng trong request không đọc lại được/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Khôi phục request' })).toBeNull();
  });
});
