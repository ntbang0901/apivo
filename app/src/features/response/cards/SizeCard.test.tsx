import { render, screen, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { hop, sendReport } from '../../../../tests/report';
import { SizeCard } from './SizeCard';

function show(extra: Partial<ResponseView>) {
  const response = { ...(sendReport().response as ResponseView), ...extra };
  const report = sendReport({ response, hops: [hop({ headerBytes: 200, bodyBytes: 50 })] });
  render(<SizeCard report={report} />);
}
const packed = [{ name: 'Content-Encoding', value: 'gzip', secret: false }];

test('mỗi chiều có header, body và tổng, phần nhận về đứng trước', () => {
  show({ headerBytes: 100, bodyBytes: 500, size: 500 });
  const sum = within(screen.getByRole('row', { name: /^Tổng cộng/ }));
  expect(sum.getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['600 B', '250 B']);
  expect(screen.queryByText(/nén/)).toBeNull();
});

test('nén rất tốt cũng không làm tròn thành 100%', () => {
  show({ headers: packed, bodyBytes: 1, size: 32_000 });
  expect(screen.getByText(/Nén bớt được 99,9%/)).toBeVisible();
});

test('body quá nhỏ thì nén làm nó to ra, không ghi số âm', () => {
  show({ headers: packed, bodyBytes: 40, size: 20 });
  expect(screen.getByText(/không làm body nhỏ đi/)).toBeVisible();
});
