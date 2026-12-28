import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import type { Pair, ResponseView } from '@/engine/api';
import { platform } from '@/platform';
import { showReport } from '@/state/send';
import { hop, sendReport } from '../../../../tests/report';
import { HeadersSection } from './HeadersSection';

const pair = (name: string, value: string, secret = false): Pair => ({ name, value, secret });

beforeEach(() => {
  const { response } = sendReport();
  const headers = [
    pair('Content-Type', 'text/html'),
    pair('X-Tên', 'xin chào'),
    pair('Vary', 'Accept'),
    pair('Vary', 'Origin'),
    pair('Set-Cookie', 'id=rat-kin', true),
  ];
  const trailers = [pair('X-Checksum', 'abc')];
  showReport(
    'a',
    sendReport({
      response: { ...(response as ResponseView), headers, trailers },
      hops: [hop({ headers: [pair('Accept', '*/*')] })],
    }),
  );
  render(<HeadersSection id="a" />);
});

const search = (text: string) => userEvent.type(screen.getByRole('searchbox'), text);

test('header trùng tên hiện đủ, trailer nằm riêng', () => {
  expect(screen.getAllByText('Vary')).toHaveLength(2);
  expect(screen.getByRole('region', { name: 'Trailers, sent after the body' })).toHaveTextContent(
    'abc',
  );
});

test('bảng có hàng tiêu đề Key và Value, mỗi dòng chép được giá trị hoặc cả dòng', async () => {
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  const [table] = screen.getAllByRole('table');
  const columns = within(table as HTMLElement).getAllByRole('columnheader');
  expect(columns.map((column) => column.textContent)).toEqual(['Key', 'Value']);
  const row = within(table as HTMLElement).getByRole('row', { name: /X-Tên/ });
  await userEvent.click(within(row).getByRole('button', { name: 'Copy value' }));
  expect(copy).toHaveBeenLastCalledWith('xin chào');
  await userEvent.click(within(row).getByRole('button', { name: 'Copy row' }));
  expect(copy).toHaveBeenLastCalledWith("/didn't make this body smaller/");
});

test('giá trị bí mật che tới khi bấm xem', async () => {
  expect(screen.queryByText('id=rat-kin')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
  expect(screen.getByText('id=rat-kin')).toBeVisible();
});

test('tìm theo tên lẫn giá trị, không phân biệt hoa thường', async () => {
  await search('XIN');
  expect(screen.getByText('X-Tên')).toBeVisible();
  expect(screen.queryByText('Vary')).toBeNull();
});

test('tìm không lộ ra giá trị đang che có gì', async () => {
  await search('rat-kin');
  expect(screen.getByText('No matching headers')).toBeVisible();
});

test('xem được header đã gửi', async () => {
  await userEvent.click(screen.getByRole('radio', { name: 'Sent' }));
  expect(screen.getByText('Accept')).toBeVisible();
  expect(screen.queryByText('Vary')).toBeNull();
});

test('chép tất cả thì chỉ chép những dòng đang hiện, và che bí mật', async () => {
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  await search('e');
  await userEvent.click(screen.getByRole('button', { name: 'Copy all' }));
  expect(copy).toHaveBeenCalledWith(
    'Content-Type: text/html\nVary: Accept\nSet-Cookie: ****\nX-Checksum: abc',
  );
});
