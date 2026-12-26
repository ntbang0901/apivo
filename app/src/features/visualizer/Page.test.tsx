import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { Page } from './Page';

afterEach(() => void delete platform.inspectVisualizer);

const view = { template: '<b>{{a}}</b>', data: { a: 1 }, options: null };
const name = 'Công cụ kiểm tra trang hiển thị';
const show = () => {
  fakeEngine({ 'visualizer.page': () => ({ name: 'visualizer/1' }) });
  render(<Page id="xem" report={sendReport()} view={view} />);
  return screen.findByTitle('Trang hiển thị');
};

test('không có công cụ kiểm tra thì không vẽ nút', async () => {
  expect(await show()).toHaveAttribute('sandbox', 'allow-scripts');
  expect(screen.queryByRole('button', { name })).toBeNull();
});

test('cửa sổ có công cụ kiểm tra thì nút gọi nó', async () => {
  const inspect = vi.fn();
  platform.inspectVisualizer = inspect;
  await show();
  await userEvent.click(screen.getByRole('button', { name }));
  expect(inspect).toHaveBeenCalledOnce();
});
