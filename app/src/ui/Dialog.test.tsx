import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { Dialog } from './Dialog';
import { ask, DialogHost } from './dialogs';
import { Select } from './Select';
import { TextField } from './TextField';

const nothing = () => {};

/** One click on the backdrop. `count` is which click of a rapid series. */
function pressOutside(count: number) {
  const backdrop = document.querySelector('[class*="backdrop"]');
  if (!backdrop) throw new Error('no dialog backdrop');
  for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'] as const) {
    fireEvent(backdrop, new MouseEvent(type, { bubbles: true, detail: count }));
  }
}

describe('clicking outside a dialog', () => {
  it('closes it, except the second click of a double click on the button that opened it', async () => {
    const close = vi.fn();
    render(<Dialog title="Hỏi" onClose={close} onSubmit={nothing} />);
    await focused(screen.getByRole('button', { name: 'Done' }));
    pressOutside(2);
    expect(close).not.toHaveBeenCalled();
    pressOutside(1);
    expect(close).toHaveBeenCalledOnce();
  });
});
const focused = (element: HTMLElement) => vi.waitFor(() => expect(element).toHaveFocus());

describe('focus when a dialog has just opened', () => {
  it('is on the first input, not the close button', async () => {
    render(
      <Dialog title="Lưu" onClose={nothing} onSubmit={nothing}>
        <TextField label="Tên" value="" onChange={nothing} />
      </Dialog>,
    );
    await focused(screen.getByRole('textbox', { name: 'Tên' }));
  });

  it('skips the hidden inputs that selects bring along', async () => {
    render(
      <Dialog title="Chuyển" onClose={nothing} onSubmit={nothing}>
        <Select
          label="Workspace"
          value="a"
          options={[{ value: 'a', label: 'A' }]}
          onChange={nothing}
        />
        <TextField label="Tên" value="" onChange={nothing} />
      </Dialog>,
    );
    await focused(screen.getByRole('textbox', { name: 'Tên' }));
  });

  it('is where the content says', async () => {
    render(
      <Dialog title="Phím tắt" onClose={nothing} onSubmit={nothing}>
        <input aria-label="Ô khác" />
        <button type="button" data-first-focus>
          Bấm phím
        </button>
      </Dialog>,
    );
    await focused(screen.getByRole('button', { name: 'Bấm phím' }));
  });

  it('skips the hidden input accompanying a select', async () => {
    render(
      <Dialog title="Lấy từ" onClose={nothing} onSubmit={nothing} submitDisabled>
        <Select label="Nơi" value="a" options={[{ value: 'a', label: 'A' }]} onChange={nothing} />
      </Dialog>,
    );
    await focused(screen.getByRole('dialog'));
  });

  it('moves to the primary button once it becomes pressable, if the user has not gone elsewhere', async () => {
    const box = (submitDisabled: boolean) => (
      <Dialog title="Xuất" onClose={nothing} onSubmit={nothing} submitDisabled={submitDisabled}>
        <button type="button">Khác</button>
      </Dialog>
    );
    const { rerender } = render(box(true));
    await focused(screen.getByRole('dialog'));
    rerender(box(false));
    expect(screen.getByRole('button', { name: 'Done' })).toHaveFocus();

    screen.getByRole('button', { name: 'Khác' }).focus();
    rerender(box(true));
    rerender(box(false));
    expect(screen.getByRole('button', { name: 'Khác' })).toHaveFocus();
  });

  it('comes back to the content once work that failed is over, unless the user went elsewhere', async () => {
    const box = (busy: boolean) => (
      <Dialog title="Nối" onClose={nothing} onSubmit={nothing} busy={busy}>
        <TextField label="Địa chỉ" value="a" onChange={nothing} />
      </Dialog>
    );
    const { rerender } = render(box(false));
    const address = screen.getByRole('textbox', { name: 'Địa chỉ' });
    await focused(address);
    // What WebKit does when a button is pressed with the mouse.
    screen.getByRole('dialog').focus();
    rerender(box(true));
    expect(screen.getByRole('dialog')).toHaveFocus();
    rerender(box(false));
    expect(address).toHaveFocus();

    screen.getByRole('button', { name: 'Cancel' }).focus();
    rerender(box(true));
    rerender(box(false));
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
  });

  it('moves to the primary button even when it became pressable right before the dialog took focus', async () => {
    const box = (submitDisabled: boolean) => (
      <Dialog title="Xuất" onClose={nothing} onSubmit={nothing} submitDisabled={submitDisabled} />
    );
    const { rerender } = render(box(true));
    // Base UI picks the focus target in a microtask, then moves there a frame later.
    await Promise.resolve();
    rerender(box(false));
    expect(screen.getByRole('dialog')).not.toHaveFocus();
    await focused(screen.getByRole('button', { name: 'Done' }));

    screen.getByRole('dialog').focus();
    expect(screen.getByRole('dialog')).toHaveFocus();
  });

  it('is on the primary button, unless that button destroys data', async () => {
    const { unmount } = render(<Dialog title="Hỏi" onClose={nothing} onSubmit={nothing} />);
    await focused(screen.getByRole('button', { name: 'Done' }));
    unmount();
    render(<Dialog title="Xóa?" danger onClose={nothing} onSubmit={nothing} />);
    await focused(screen.getByRole('button', { name: 'Cancel' }));
  });
});

describe('focus after the dialog closes', () => {
  function Page() {
    const [isOpen, setOpen] = useState(false);
    const close = () => setOpen(false);
    return (
      <>
        <button type="button" onClick={() => setOpen(true)}>
          Mở hộp
        </button>
        <input aria-label="Ô ngoài" />
        {isOpen && (
          <Dialog title="Đổi tên" onClose={close} onSubmit={close}>
            <TextField label="Tên" value="a" onChange={nothing} autoFocus />
          </Dialog>
        )}
      </>
    );
  }

  it.each(['{Escape}', '{Enter}'])('goes back to the opener after %s', async (key) => {
    render(<Page />);
    await userEvent.click(screen.getByRole('button', { name: 'Mở hộp' }));
    await focused(screen.getByRole('textbox', { name: 'Tên' }));
    await userEvent.keyboard(key);
    await focused(screen.getByRole('button', { name: 'Mở hộp' }));
  });

  it('goes back to a pressed button that the browser gave no focus', async () => {
    render(<Page />);
    const opener = screen.getByRole('button', { name: 'Mở hộp' });
    fireEvent.pointerDown(opener);
    fireEvent.click(opener);
    await focused(screen.getByRole('textbox', { name: 'Tên' }));
    await userEvent.keyboard('{Escape}');
    await focused(opener);
  });

  it('stays in a dialog that opens as the one before closes, then goes back to the first opener', async () => {
    render(
      <>
        <button
          type="button"
          onClick={async () => {
            await ask({ title: 'Một', label: 'Tên', initial: 'a' });
            await ask({ title: 'Hai', label: 'Đường dẫn', initial: 'b' });
          }}
        >
          Mở hai hộp
        </button>
        <DialogHost />
      </>,
    );
    const opener = screen.getByRole('button', { name: 'Mở hai hộp' });
    fireEvent.pointerDown(opener);
    fireEvent.click(opener);
    await focused(await screen.findByRole('textbox', { name: 'Tên' }));
    await userEvent.keyboard('{Enter}');
    const next = await screen.findByRole('textbox', { name: 'Đường dẫn' });
    await new Promise((done) => setTimeout(done, 50));
    expect(next).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    await focused(opener);
  });
});
