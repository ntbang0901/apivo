import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { X } from 'lucide-react';
import { describe, expect, it, vi } from 'vitest';
import { Button, IconButton } from './Button';
import { TooltipProvider } from './Tooltip';

describe('Button', () => {
  it('hovering shows the shortcut written for the operating system in use', async () => {
    render(
      <TooltipProvider delay={0}>
        <Button shortcut="Mod+S">Save</Button>
      </TooltipProvider>,
    );
    await userEvent.hover(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Ctrl+S')).toBeVisible();
  });

  it('moving to another button changes the tooltip with it and leaves no shortcut of the previous one', async () => {
    render(
      <TooltipProvider delay={0}>
        <IconButton label="Save" icon={X} shortcut="Mod+S" />
        <IconButton label="Xóa 🗑" icon={X} />
      </TooltipProvider>,
    );
    await userEvent.hover(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Ctrl+S')).toBeVisible();
    await userEvent.hover(screen.getByRole('button', { name: 'Xóa 🗑' }));
    expect(await screen.findByText('Xóa 🗑')).toBeVisible();
    expect(screen.queryByText('Ctrl+S')).toBeNull();
    expect(screen.queryByText('Save')).toBeNull();
  });
});

describe('a button that cannot be pressed yet', () => {
  it('pressing does nothing, but tabbing to it shows why', async () => {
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

it('a busy button keeps the keyboard and does nothing when pressed again', async () => {
  const submit = vi.fn((event) => event.preventDefault());
  const press = vi.fn();
  const form = (busy: boolean) => (
    <form onSubmit={submit}>
      <Button type="submit" busy={busy} onClick={press}>
        Save
      </Button>
    </form>
  );
  const { rerender } = render(form(false));
  const button = screen.getByRole('button', { name: 'Save' });
  button.focus();
  rerender(form(true));
  expect(button).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  await userEvent.click(button);
  expect(press).not.toHaveBeenCalled();
  expect(submit).not.toHaveBeenCalled();
});

it('a busy button without an icon keeps its words, so its width stays the same', () => {
  vi.useFakeTimers();
  const { rerender } = render(<Button>Mở file</Button>);
  rerender(<Button busy>Mở file</Button>);
  act(() => vi.advanceTimersByTime(250));
  const button = screen.getByRole('button', { name: 'Mở file' });
  expect(button.querySelector('[data-waiting]')).not.toBeNull();
  expect(button.firstChild).toHaveTextContent('Mở file');
  vi.useRealTimers();
});
