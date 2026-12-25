import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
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
