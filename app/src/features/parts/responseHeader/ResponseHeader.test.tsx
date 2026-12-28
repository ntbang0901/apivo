import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import type { EditorSection } from '@/shell/registry';
import { ResponseHeader } from './ResponseHeader';

const Nothing = () => null;
const sections: EditorSection[] = [
  { id: 'body', order: 10, title: () => 'Body', component: Nothing },
  {
    id: 'tests',
    order: 40,
    title: () => 'Kết quả test',
    component: Nothing,
    useMark: () => '1/2',
    useFailing: () => true,
    brief: () => 'Test',
  },
  { id: 'vẽ', order: 15, title: () => 'Hiển thị', component: Nothing, under: 'body' },
];

function Row({ start = 'body' }: { start?: string }) {
  const [current, setCurrent] = useState(start);
  return (
    <ResponseHeader
      id="a"
      label="Các mục của response"
      sections={sections}
      current={current}
      onChange={setCurrent}
    >
      <span data-shed="1">chữ của nút lưu</span>
      <span data-shed="5">12 KB</span>
    </ResponseHeader>
  );
}

/** jsdom không đo được, nên giả một hàng chỉ vừa sau khi đã gom các mục. */
const narrow = () => {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100);
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.hasAttribute('data-collapsed') ? 90 : 200;
  });
};
afterEach(() => vi.restoreAllMocks());

test('mục nằm dưới mục khác không đứng trên hàng, mục đó vẫn đang chọn', () => {
  render(<Row start="vẽ" />);
  const tabs = screen.getAllByRole('tab');
  expect(tabs.map((tab) => tab.textContent)).toEqual(['Body', 'Kết quả test1/2']);
  expect(tabs[0]).toHaveAttribute('aria-selected', 'true');
});

test('hàng rộng thì không bớt gì', () => {
  render(<Row />);
  expect(screen.getByText('chữ của nút lưu')).not.toHaveAttribute('data-gone');
  expect(screen.getByText('12 KB')).not.toHaveAttribute('data-gone');
});

test('hàng hẹp thì bớt theo nấc, gom mục và vừa đủ thì dừng', async () => {
  narrow();
  const user = userEvent.setup();
  render(<Row />);
  expect(screen.getByText('chữ của nút lưu')).toHaveAttribute('data-gone');
  expect(screen.getByText('12 KB')).not.toHaveAttribute('data-gone');
  await user.click(screen.getByRole('button', { name: 'Response section: Body' }));
  const menu = await screen.findByRole('menu');
  expect(within(menu).getAllByRole('menuitem')).toHaveLength(2);
  await user.keyboard('{Escape}');
  await user.click(screen.getByRole('button', { name: 'Test1/2' }));
  expect(screen.getByRole('button', { name: 'Response section: Test results' })).toBeVisible();
  // Mục đang mở đã có tên trên nút gom, không nhắc lại bên cạnh.
  expect(screen.queryByRole('button', { name: 'Test1/2' })).toBeNull();
});
