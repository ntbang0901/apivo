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

test('each direction has headers, body and total, received first', () => {
  show({ headerBytes: 100, bodyBytes: 500, size: 500 });
  const sum = within(screen.getByRole('row', { name: /^Total/ }));
  expect(sum.getAllByRole('cell').map((cell) => cell.textContent)).toEqual(['600 B', '250 B']);
  expect(screen.queryByText(/decompressed/)).toBeNull();
});

test('very good compression is not rounded up to 100%', () => {
  show({ headers: packed, bodyBytes: 1, size: 32_000 });
  expect(screen.getByText(/Compression saved 99\.9%/)).toBeVisible();
});

test('a tiny body grows when compressed, without a negative number', () => {
  show({ headers: packed, bodyBytes: 40, size: 20 });
  expect(screen.getByText(/didn't make this body smaller/)).toBeVisible();
});
