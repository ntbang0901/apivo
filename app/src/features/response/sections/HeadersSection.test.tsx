import { render, screen } from '@testing-library/react';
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
  expect(screen.getByRole('region', { name: 'Trailer, đến sau body' })).toHaveTextContent('abc');
});

test('tìm theo tên lẫn giá trị, không phân biệt hoa thường', async () => {
  await search('XIN');
  expect(screen.getByText('X-Tên')).toBeVisible();
  expect(screen.queryByText('Vary')).toBeNull();
});

test('tìm không lộ ra giá trị đang che có gì', async () => {
  await search('rat-kin');
  expect(screen.getByText('Không có header nào khớp')).toBeVisible();
});

test('xem được header đã gửi', async () => {
  await userEvent.click(screen.getByRole('radio', { name: 'Đã gửi' }));
  expect(screen.getByText('Accept')).toBeVisible();
  expect(screen.queryByText('Vary')).toBeNull();
});

test('chép tất cả thì chỉ chép những dòng đang hiện, và che bí mật', async () => {
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  await search('e');
  await userEvent.click(screen.getByRole('button', { name: 'Chép tất cả' }));
  expect(copy).toHaveBeenCalledWith(
    'Content-Type: text/html\nVary: Accept\nSet-Cookie: ****\nX-Checksum: abc',
  );
});
