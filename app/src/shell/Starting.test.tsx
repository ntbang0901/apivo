import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { BEFORE } from '@/ui/delay';
import { fillPage } from '../brand/boot';
import style from '../brand/boot.css?raw';
import { HOLD, MORPH } from '../brand/naming';
import { NAMING, STUCK } from './Opening';
import { Safe } from './Safe';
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
    expect(screen.queryByText(/Unlocked/)).toBeNull();
    pass(NAMING);
    expect(screen.getByRole('status')).toHaveTextContent('Opening Cửa hàng sách…');
    pass(STUCK - NAMING - 1);
    expect(screen.queryByRole('button')).toBeNull();
    pass(1);
    expect(screen.getByRole('button', { name: 'Open another workspace' })).toBeInTheDocument();
  });

  it('phần ruột chưa trả lời thì lối ra là tải lại trang', async () => {
    const reload = vi.spyOn(platform, 'reload').mockReturnValue(undefined);
    render(<Starting />);
    pass(NAMING);
    expect(screen.getByRole('status')).toHaveTextContent('Starting…');
    pass(STUCK - NAMING);
    vi.useRealTimers();
    await userEvent.click(screen.getByRole('button', { name: 'Reload' }));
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
    expect(boot).toHaveTextContent('Starting…');
    unmount();
    dismissBoot();
    expect(boot).toHaveAttribute('data-leaving');
    pass(150);
    expect(boot).not.toBeInTheDocument();
  });

  const stage = () => {
    const page = new DOMParser().parseFromString(fillPage('<!--boot-->', ''), 'text/html');
    document.body.append(document.getElementById('boot') ?? (page.getElementById('boot') as Node));
    return document.querySelector('#boot [data-part="v"]') as SVGElement;
  };

  it('tên chỉ biến thành dấu khi mở lâu hơn ngưỡng, và sẵn sàng giữa chừng thì dừng ngay', () => {
    const v = stage();
    const name = v.getAttribute('d');
    const loaded = performance.now();
    const { unmount } = render(<Starting />);
    pass(Math.max(0, QUICK - loaded) + HOLD - 1);
    expect(v.getAttribute('d')).toBe(name);
    pass(MORPH / 2);
    const halfway = v.getAttribute('d');
    expect(halfway).not.toBe(name);
    unmount();
    pass(MORPH);
    expect(v.getAttribute('d')).toBe(halfway);
  });

  it('khung vẽ lại giữa chừng, như khi đổi ngôn ngữ, thì chuyển động đi tiếp chứ không về đầu', () => {
    const v = stage();
    const { unmount } = render(<Starting />);
    pass(QUICK + HOLD + MORPH / 2);
    const halfway = v.getAttribute('d');
    unmount();
    render(<Starting />);
    pass(50);
    expect(v.getAttribute('d')).not.toBe(halfway);
    pass(MORPH / 2);
    expect(document.querySelector('#boot [data-part="landed"]')).toHaveAttribute(
      'display',
      'inline',
    );
  });

  it('app vẽ hỏng ngay lúc mở thì lời báo không bị màn khởi động che', () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const boot = stage().closest('#boot') as HTMLElement;
    const Broken = () => {
      throw new Error('hỏng');
    };
    render(
      <Safe place="app">
        <Broken />
      </Safe>,
    );
    expect(screen.getByText('This part ran into an error')).toBeInTheDocument();
    pass(150);
    expect(boot).not.toBeInTheDocument();
  });

  it('đổi workspace xong ngay thì không có dấu nào nháy lên', () => {
    const { container } = render(<Starting />);
    pass(BEFORE - 1);
    expect(container.querySelector('svg.mark')).toBeNull();
    pass(1);
    expect(container.querySelector('svg.mark')).not.toBeNull();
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
