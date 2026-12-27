import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import style from '../brand/boot.css?raw';
import { NAMING, STUCK } from './Opening';
import { appearIfSlow, dismissBoot, QUICK, Starting } from './Starting';

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: false });
  useSession.setState({ phase: 'starting', opening: null });
});
afterEach(() => {
  vi.useRealTimers();
  document.getElementById('boot')?.remove();
});
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms));

describe('khi nào hiện cửa sổ', () => {
  it('chỉ hiện cửa sổ đang ẩn khi mở lâu hơn ngưỡng, tính từ lúc trang nạp', () => {
    const appear = vi.fn();
    const loaded = performance.now();
    appearIfSlow(appear);
    pass(Math.max(0, QUICK - loaded - 1));
    expect(appear).not.toHaveBeenCalled();
    pass(1);
    expect(appear).toHaveBeenCalledOnce();
  });

  it('màn khởi động của trang cũng đợi đúng ngưỡng đó mới hiện', () => {
    expect(style).toContain(`boot-show 0s ${QUICK}ms`);
  });
});

describe('màn khởi động', () => {
  it('im lặng lúc đầu, rồi nói đang mở gì, lâu quá thì đưa lối ra', async () => {
    useSession.setState({ opening: '/nha/Cửa hàng sách' });
    render(<Starting />);
    expect(screen.queryByText(/Đang mở/)).toBeNull();
    pass(NAMING);
    expect(screen.getByRole('status')).toHaveTextContent('Đang mở Cửa hàng sách…');
    pass(STUCK - NAMING - 1);
    expect(screen.queryByRole('button')).toBeNull();
    pass(1);
    expect(screen.getByRole('button', { name: 'Mở workspace khác' })).toBeInTheDocument();
  });

  it('phần ruột chưa trả lời thì lối ra là tải lại trang', async () => {
    const reload = vi.spyOn(platform, 'reload').mockReturnValue(undefined);
    render(<Starting />);
    pass(NAMING);
    expect(screen.getByRole('status')).toHaveTextContent('Đang khởi động…');
    pass(STUCK - NAMING);
    vi.useRealTimers();
    await userEvent.click(screen.getByRole('button', { name: 'Tải lại' }));
    expect(reload).toHaveBeenCalled();
  });

  it('lần đầu viết vào khung đã có sẵn trên trang, xong thì gỡ cả khung', () => {
    document.body.insertAdjacentHTML(
      'beforeend',
      '<div id="boot"><div id="boot-words"></div></div>',
    );
    const boot = document.getElementById('boot') as HTMLElement;
    const { unmount } = render(<Starting />);
    pass(NAMING);
    expect(boot).toHaveTextContent('Đang khởi động…');
    unmount();
    dismissBoot();
    expect(boot).toHaveAttribute('data-leaving');
    pass(150);
    expect(boot).not.toBeInTheDocument();
  });

  it('chưa kịp thấy màn khởi động thì gỡ luôn, không mờ dần', () => {
    document.body.insertAdjacentHTML(
      'beforeend',
      '<div id="boot" style="visibility:hidden"></div>',
    );
    dismissBoot();
    expect(document.getElementById('boot')).toBeNull();
  });
});
