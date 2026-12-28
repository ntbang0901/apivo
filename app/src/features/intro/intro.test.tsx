import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Fragment } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';
import { register } from '@/shell/registry';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillKnown, known } from '../../../tests/workspaces';
import { fillWorld } from '../../../tests/world';
import { intro } from '.';
import { IntroHost } from './IntroHost';
import { closeIntro, kept, replayIntro, useReplay } from './state';

register(intro);

const fresh = { step: 0, done: false, tourDue: false };
const remembered = () => useSettings.getState().intro;
const dialog = () => screen.queryByRole('dialog');

function open(change = fresh, list: ReturnType<typeof known>[] = []) {
  fillWorld([], { intro: change });
  fillKnown(list);
  useSession.setState({ phase: 'welcome', workspace: null });
  render(<App />);
}

/** Như `App`: đổi ngôn ngữ thì vẽ lại tất cả. */
function App() {
  const language = useSettings((settings) => settings.language);
  return (
    <Fragment key={language}>
      <IntroHost />
      <DialogHost />
    </Fragment>
  );
}

beforeEach(() => {
  fakeEngine();
  useReplay.setState({ step: null });
  Object.assign(kept, { greeted: false, choosing: -1 });
});

describe('giới thiệu lần đầu', () => {
  it('máy mới thì thấy, đi tới đi lui và nhớ đang đứng ở bước nào', async () => {
    open();
    expect(await screen.findByRole('dialog', { name: /^Welcome/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Next' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('dialog', { name: 'What do you use today?' })).toBeInTheDocument();
    expect(remembered().step).toBe(2);
    await userEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(remembered().step).toBe(1);
  });

  it('tắt giữa chừng rồi mở lại thì vào đúng bước đó', async () => {
    open({ ...fresh, step: 2 });
    expect(
      await screen.findByRole('dialog', { name: 'What do you use today?' }),
    ).toBeInTheDocument();
  });

  it.each([1, 2, 3])('bỏ qua được ở bước %i, và không hiện lại', async (step) => {
    open({ ...fresh, step });
    await userEvent.click(await screen.findByRole('button', { name: 'Skipped' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered()).toMatchObject({ done: true, tourDue: true });
  });

  const name = () => document.querySelector('svg.naming [data-part="landed"]') as SVGElement;

  it('tên biến thành dấu một lần, đổi ngôn ngữ không chạy lại', async () => {
    open();
    await screen.findByRole('dialog');
    expect(name()).toHaveAttribute('display', 'none');
    await userEvent.click(screen.getByRole('radio', { name: 'English' }));
    await waitFor(() => expect(name()).not.toHaveAttribute('display', 'none'));
  });

  it('đổi ngôn ngữ bằng bàn phím thì con trỏ ở lại chỗ đang chọn', async () => {
    open();
    await screen.findByRole('dialog');
    screen.getAllByRole('radio', { name: 'System' })[0]?.focus();
    await userEvent.keyboard('{ArrowRight}');
    await waitFor(() => expect(screen.getByRole('radio', { name: 'Tiếng Việt' })).toHaveFocus());
    await userEvent.keyboard('{ArrowRight}');
    await waitFor(() => expect(screen.getByRole('radio', { name: 'English' })).toHaveFocus());
  });

  it('phím Esc là bỏ qua', async () => {
    open();
    await screen.findByRole('dialog');
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered().done).toBe(true);
  });

  it('người đã có workspace không bị chặn, cũng không được mời dạo', async () => {
    open(fresh, [known('kho')]);
    await waitFor(() => expect(remembered().done).toBe(true));
    expect(dialog()).toBeNull();
    expect(remembered().tourDue).toBe(false);
  });

  it('xem lại thì bắt đầu từ bước đầu và không đụng tới điều đã nhớ', async () => {
    open({ step: 3, done: true, tourDue: false }, [known('kho')]);
    expect(dialog()).toBeNull();
    replayIntro();
    await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
    expect(screen.getByRole('dialog', { name: 'What do you use today?' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Skipped' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered()).toEqual({ step: 3, done: true, tourDue: false });
  });

  it('xem lại rồi mở workspace từ đó thì phần giới thiệu nhường chỗ, không mời dạo nữa', async () => {
    open({ step: 0, done: true, tourDue: false }, [known('kho')]);
    replayIntro();
    await userEvent.click(await screen.findByRole('button', { name: 'Next' }));
    act(() => useSession.setState({ phase: 'starting' }));
    act(() => useSession.setState({ phase: 'open' }));
    await waitFor(() => expect(dialog()).toBeNull());
    closeIntro();
    expect(remembered()).toEqual({ step: 0, done: true, tourDue: false });
  });

  it('mở lại từ thanh menu khi lần đầu chưa đi hết thì bỏ qua một lần là xong', async () => {
    open({ ...fresh, step: 2 });
    await screen.findByRole('dialog');
    act(replayIntro);
    await userEvent.click(await screen.findByRole('button', { name: 'Skipped' }));
    await waitFor(() => expect(dialog()).toBeNull());
    expect(remembered().done).toBe(true);
  });
});
