import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { ReadRow, ReadTable } from './ReadTable';

const row = (secret: boolean) =>
  render(
    <ReadTable>
      <ReadRow name="Authorization" value="Bearer abc" secret={secret} />
    </ReadTable>,
  );

describe('ReadRow', () => {
  it('che giá trị bí mật tới khi người dùng bấm xem', async () => {
    row(true);
    expect(screen.queryByText('Bearer abc')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Hiện giá trị' }));
    expect(screen.getByText('Bearer abc')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Che giá trị' }));
    expect(screen.queryByText('Bearer abc')).not.toBeInTheDocument();
  });

  it('chép được giá trị thật mà không cần mở ra', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    row(true);
    await userEvent.click(screen.getByRole('button', { name: 'Chép giá trị' }));
    expect(copy).toHaveBeenCalledWith('Bearer abc');
  });

  it('giá trị rất dài thì gấp lại, chép vẫn đủ', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    const value = `${'a'.repeat(5000)}cuối`;
    render(
      <ReadTable>
        <ReadRow name="Cookie" value={value} />
      </ReadTable>,
    );
    expect(document.body).not.toHaveTextContent('cuối');
    await userEvent.click(screen.getByRole('button', { name: 'Chép giá trị' }));
    expect(copy).toHaveBeenCalledWith(value);
    await userEvent.click(screen.getByRole('button', { name: /^Hiện hết/ }));
    expect(document.body).toHaveTextContent('acuối');
  });

  it('giá trị thường thì hiện luôn, không có nút che', () => {
    row(false);
    expect(screen.getByText('Bearer abc')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Hiện giá trị' })).not.toBeInTheDocument();
  });
});
