import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { Dialog } from './Dialog';
import { ask, DialogHost } from './dialogs';
import { Select } from './Select';
import { TextField } from './TextField';

const nothing = () => {};

/** Một cú bấm lên nền. `count` là lần bấm thứ mấy trong một cú bấm liên tiếp. */
function pressOutside(count: number) {
  const backdrop = document.querySelector('[class*="backdrop"]');
  if (!backdrop) throw new Error('không thấy nền của hộp thoại');
  for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'] as const) {
    fireEvent(backdrop, new MouseEvent(type, { bubbles: true, detail: count }));
  }
}

describe('bấm ra ngoài hộp thoại', () => {
  it('đóng nó, trừ lần bấm thứ hai của cú bấm đúp vào nút vừa mở nó', async () => {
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

describe('con trỏ khi hộp thoại vừa mở', () => {
  it('nằm ở ô nhập đầu tiên chứ không ở nút đóng', async () => {
    render(
      <Dialog title="Lưu" onClose={nothing} onSubmit={nothing}>
        <TextField label="Tên" value="" onChange={nothing} />
      </Dialog>,
    );
    await focused(screen.getByRole('textbox', { name: 'Tên' }));
  });

  it('bỏ qua ô ẩn mà các ô chọn đặt kèm', async () => {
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

  it('nằm ở nơi nội dung chỉ định', async () => {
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

  it('bỏ qua ô nhập ẩn đi kèm hộp chọn', async () => {
    render(
      <Dialog title="Lấy từ" onClose={nothing} onSubmit={nothing} submitDisabled>
        <Select label="Nơi" value="a" options={[{ value: 'a', label: 'A' }]} onChange={nothing} />
      </Dialog>,
    );
    await focused(screen.getByRole('dialog'));
  });

  it('tới nút chính khi nút đó vừa bấm được, nếu người dùng chưa đi đâu', async () => {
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

  it('tới nút chính cả khi nút bấm được ngay trước lúc hộp nhận con trỏ', async () => {
    const box = (submitDisabled: boolean) => (
      <Dialog title="Xuất" onClose={nothing} onSubmit={nothing} submitDisabled={submitDisabled} />
    );
    const { rerender } = render(box(true));
    // Base UI chọn chỗ nhận con trỏ ở microtask, rồi một khung hình sau mới đưa tới.
    await Promise.resolve();
    rerender(box(false));
    expect(screen.getByRole('dialog')).not.toHaveFocus();
    await focused(screen.getByRole('button', { name: 'Done' }));

    screen.getByRole('dialog').focus();
    expect(screen.getByRole('dialog')).toHaveFocus();
  });

  it('nằm ở nút chính, trừ khi nút đó làm mất dữ liệu', async () => {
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
