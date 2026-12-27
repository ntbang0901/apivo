import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { create } from 'zustand';
import type { EditorSection } from '@/shell/registry';
import { SectionBar, useOpenSection } from './sections';

const useCharts = create<{ count: number }>(() => ({ count: 0 }));

const SECTIONS: EditorSection[] = [
  { id: 'body', title: () => 'Nội dung', order: 10, component: () => <p>đang xem nội dung</p> },
  {
    id: 'chart',
    title: () => 'Biểu đồ',
    order: 20,
    component: () => <p>đang xem biểu đồ</p>,
    useShown: () => useCharts(({ count }) => count > 0),
    useMark: () => useCharts(({ count }) => count),
  },
];

function Pane() {
  const { current, choose } = useOpenSection('thử', 'a', SECTIONS);
  if (!current) return null;
  const { component: Current } = current;
  return (
    <>
      <SectionBar
        id="a"
        label="Các mục"
        sections={SECTIONS}
        current={current.id}
        onChange={choose}
      />
      <Current id="a" />
    </>
  );
}

beforeEach(() => useCharts.setState({ count: 0 }));

test('mục chỉ hiện khi có gì để xem', () => {
  render(<Pane />);
  expect(screen.queryByRole('tab', { name: /Biểu đồ/ })).toBeNull();

  act(() => useCharts.setState({ count: 3 }));

  expect(screen.getByRole('tab', { name: /Biểu đồ/ })).toHaveTextContent('Biểu đồ3');
});

test('mục đang mở biến mất thì về mục đầu, có lại thì mở lại', async () => {
  useCharts.setState({ count: 1 });
  render(<Pane />);
  await userEvent.click(screen.getByRole('tab', { name: /Biểu đồ/ }));
  expect(screen.getByText('đang xem biểu đồ')).toBeVisible();

  act(() => useCharts.setState({ count: 0 }));
  expect(screen.getByText('đang xem nội dung')).toBeVisible();

  act(() => useCharts.setState({ count: 1 }));
  expect(screen.getByText('đang xem biểu đồ')).toBeVisible();
});

test('mục được đánh dấu mở đầu tiên vẫn mở ra dù có mục đứng trước', () => {
  const [body, chart] = SECTIONS as [EditorSection, EditorSection];
  const sections = [body, { ...chart, first: true, useShown: () => true }];
  function Wanted() {
    const { current } = useOpenSection('mới', 'b', sections);
    return <p>{current?.id}</p>;
  }
  render(<Wanted />);
  expect(screen.getByText('chart')).toBeVisible();
});
