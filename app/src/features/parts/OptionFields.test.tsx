import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { OptionSpec } from '@/engine/api';
import { OptionFields } from './OptionFields';

const SPECS: OptionSpec[] = [
  { id: 'trim', type: 'toggle', default: true },
  { id: 'indent', type: 'number', default: 2, max: 8 },
  { id: 'quote', type: 'choice', default: 'single', values: ['single', 'double'] },
];
const TEXTS = {
  trim: { title: () => 'Bỏ khoảng trắng' },
  indent: { title: () => 'Số dấu cách' },
  quote: {
    title: () => 'Kiểu dấu nháy',
    values: { single: () => 'Nháy đơn', double: () => 'Nháy kép' },
  },
};

test('lựa chọn chưa đụng tới thì hiện giá trị mặc định', () => {
  render(<OptionFields specs={SPECS} texts={TEXTS} values={{ indent: 4 }} onChange={() => {}} />);
  expect(screen.getByRole('switch', { name: 'Bỏ khoảng trắng' })).toBeChecked();
  expect(screen.getByRole('textbox', { name: 'Số dấu cách' })).toHaveValue('4');
  expect(screen.getByRole('combobox', { name: 'Kiểu dấu nháy' })).toHaveTextContent('Nháy đơn');
});

test('chọn xong thì báo đúng tên lựa chọn và giá trị mới', async () => {
  const change = vi.fn();
  render(<OptionFields specs={SPECS} texts={TEXTS} values={{}} onChange={change} />);
  await userEvent.click(screen.getByRole('switch', { name: 'Bỏ khoảng trắng' }));
  await userEvent.click(screen.getByRole('combobox', { name: 'Kiểu dấu nháy' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Nháy kép' }));
  expect(change.mock.calls).toEqual([
    ['trim', false],
    ['quote', 'double'],
  ]);
});
