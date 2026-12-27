import { act, render, renderHook, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useBusy, useSlow } from './delay';
import { ProgressBar } from './ProgressBar';
import { Skeleton } from './Skeleton';
import { BusyLine } from './Spinner';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms));

describe('chờ', () => {
  it('việc xong dưới 200 ms thì không hiện gì cả', () => {
    const shown: boolean[] = [];
    const { rerender } = renderHook(({ busy }) => shown.push(useBusy(busy), useSlow(busy)), {
      initialProps: { busy: true },
    });
    pass(199);
    rerender({ busy: false });
    pass(1000);
    expect(shown).not.toContain(true);
  });

  it('đã hiện thì đứng ít nhất 300 ms, còn thứ đứng thế nội dung thì tắt ngay', () => {
    const { result, rerender } = renderHook(
      ({ busy }) => ({ over: useBusy(busy), instead: useSlow(busy) }),
      { initialProps: { busy: true } },
    );
    pass(200);
    expect(result.current).toEqual({ over: true, instead: true });
    pass(50);
    rerender({ busy: false });
    expect(result.current).toEqual({ over: true, instead: false });
    pass(249);
    expect(result.current.over).toBe(true);
    pass(1);
    expect(result.current.over).toBe(false);
  });

  it('khung xương chỉ đọc "Đang tải" một lần, và chỉ khi phải đợi thật', () => {
    render(<Skeleton />);
    expect(screen.queryByText('Đang tải')).toBeNull();
    pass(200);
    expect(screen.getAllByText('Đang tải')).toHaveLength(1);
    expect(screen.getByRole('status')).toHaveTextContent('Đang tải');
  });

  it('dòng đang làm hiện cùng nút đi kèm sau 200 ms', () => {
    render(<BusyLine actions={<button type="button">Dừng</button>}>Đang đọc…</BusyLine>);
    expect(screen.queryByRole('button')).toBeNull();
    pass(200);
    expect(screen.getByRole('status')).toHaveTextContent('Đang đọc…');
    expect(screen.getByRole('button', { name: 'Dừng' })).toBeInTheDocument();
  });

  it('vạch chạy hiện ngay, và việc xong tức thì thì vẫn đứng đủ lâu để kịp thấy', () => {
    const { container, rerender } = render(<ProgressBar busy />);
    pass(0);
    const bar = container.querySelector('[data-waiting="bar"]');
    expect(bar).toBeInTheDocument();
    pass(20);
    rerender(<ProgressBar busy={false} />);
    pass(479);
    expect(container.firstChild).toBe(bar);
    pass(1);
    expect(container).toBeEmptyDOMElement();
  });
});
