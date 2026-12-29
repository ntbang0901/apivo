import { act, render, renderHook, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useBusy, useSlow } from './delay';
import { ProgressBar } from './ProgressBar';
import { Skeleton } from './Skeleton';
import { BusyLine } from './Spinner';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms));

describe('waiting', () => {
  it('work done under 200 ms shows nothing', () => {
    const shown: boolean[] = [];
    const { rerender } = renderHook(({ busy }) => shown.push(useBusy(busy), useSlow(busy)), {
      initialProps: { busy: true },
    });
    pass(199);
    rerender({ busy: false });
    pass(1000);
    expect(shown).not.toContain(true);
  });

  it('once shown it stays at least 300 ms, while content stand-ins turn off at once', () => {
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

  it('a skeleton reads "Loading" once, and only when there is a real wait', () => {
    render(<Skeleton />);
    expect(screen.queryByText('Loading')).toBeNull();
    pass(200);
    expect(screen.getAllByText('Loading')).toHaveLength(1);
    expect(screen.getByRole('status')).toHaveTextContent('Loading');
  });

  it('the busy line and its button show after 200 ms', () => {
    render(<BusyLine actions={<button type="button">Dừng</button>}>Đang đọc…</BusyLine>);
    expect(screen.queryByRole('button')).toBeNull();
    pass(200);
    expect(screen.getByRole('status')).toHaveTextContent('Đang đọc…');
    expect(screen.getByRole('button', { name: 'Dừng' })).toBeInTheDocument();
  });

  it('the progress line shows at once, and instant work still stays long enough to be seen', () => {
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
