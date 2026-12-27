import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Button } from './Button';
import { TooltipProvider } from './Tooltip';

describe('Button', () => {
  it('rê chuột vào thì thấy phím tắt viết theo hệ điều hành đang dùng', async () => {
    render(
      <TooltipProvider delay={0}>
        <Button shortcut="Mod+S">Lưu</Button>
      </TooltipProvider>,
    );
    await userEvent.hover(screen.getByRole('button', { name: 'Lưu' }));
    expect(await screen.findByText('Ctrl+S')).toBeVisible();
  });
});

describe('nút chưa bấm được', () => {
  it('bấm không làm gì, nhưng Tab tới thì thấy lý do', async () => {
    const pressed = vi.fn();
    render(
      <TooltipProvider delay={0}>
        <Button unavailable="Chọn ít nhất một tab" onClick={pressed}>
          Lưu 0 tab
        </Button>
      </TooltipProvider>,
    );
    const button = screen.getByRole('button', { name: 'Lưu 0 tab' });
    await userEvent.tab();
    expect(button).toHaveFocus();
    expect(await screen.findByText('Chọn ít nhất một tab')).toBeVisible();
    await userEvent.click(button);
    await userEvent.keyboard('{Enter}');
    expect(pressed).not.toHaveBeenCalled();
    expect(button).toHaveAttribute('aria-disabled', 'true');
  });
});
