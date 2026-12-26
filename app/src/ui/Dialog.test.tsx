import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Dialog } from './Dialog';
import { Select } from './Select';
import { TextField } from './TextField';

const nothing = () => {};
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

  it('nằm ở nút chính, trừ khi nút đó làm mất dữ liệu', async () => {
    const { unmount } = render(<Dialog title="Hỏi" onClose={nothing} onSubmit={nothing} />);
    await focused(screen.getByRole('button', { name: 'Xong' }));
    unmount();
    render(<Dialog title="Xóa?" danger onClose={nothing} onSubmit={nothing} />);
    await focused(screen.getByRole('button', { name: 'Hủy' }));
  });
});
