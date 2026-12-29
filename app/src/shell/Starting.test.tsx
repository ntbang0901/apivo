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

describe('when to show the window', () => {
  it('shows the hidden window only when opening takes longer than the threshold, timed from page load', () => {
    const appear = vi.fn();
    const loaded = performance.now();
    appearIfSlow(appear);
    pass(Math.max(0, QUICK - loaded - 1));
    expect(appear).not.toHaveBeenCalled();
    pass(1);
    expect(appear).toHaveBeenCalledOnce();
  });

  it("the page's boot screen also waits for that very threshold", () => {
    expect(style).toContain(`boot-show 0s ${QUICK}ms`);
  });
});

describe('the boot screen', () => {
  it('silent at first, then says what it is opening, and after too long offers a way out', async () => {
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

  it('with the engine not answering the way out is reloading the page', async () => {
    const reload = vi.spyOn(platform, 'reload').mockReturnValue(undefined);
    render(<Starting />);
    pass(NAMING);
    expect(screen.getByRole('status')).toHaveTextContent('Starting…');
    pass(STUCK - NAMING);
    vi.useRealTimers();
    await userEvent.click(screen.getByRole('button', { name: 'Reload' }));
    expect(reload).toHaveBeenCalled();
  });

  it('the first time it writes into the frame already on the page, then removes the whole frame', () => {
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

  it('the name turns into the mark only when opening takes longer than the threshold, and being ready midway stops it', () => {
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

  it('a redraw midway, as on a language change, continues the animation rather than restarting', () => {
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

  it('if the app fails to draw on opening, the notice is not covered by the boot screen', () => {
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

  it('a workspace switch finishing at once flashes no mark', () => {
    const { container } = render(<Starting />);
    pass(BEFORE - 1);
    expect(container.querySelector('svg.mark')).toBeNull();
    pass(1);
    expect(container.querySelector('svg.mark')).not.toBeNull();
  });

  it('if the boot screen was never seen it is removed without fading', () => {
    document.body.insertAdjacentHTML(
      'beforeend',
      '<div id="boot" style="visibility:hidden"></div>',
    );
    dismissBoot();
    expect(document.getElementById('boot')).toBeNull();
  });
});
