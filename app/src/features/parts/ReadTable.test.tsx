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
  it('masks a secret value until the user presses show', async () => {
    row(true);
    expect(screen.queryByText('Bearer abc')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Show value' }));
    expect(screen.getByText('Bearer abc')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Hide value' }));
    expect(screen.queryByText('Bearer abc')).not.toBeInTheDocument();
  });

  it('the real value can be copied without revealing it', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    row(true);
    await userEvent.click(screen.getByRole('button', { name: 'Copy value' }));
    expect(copy).toHaveBeenCalledWith('Bearer abc');
  });

  it('a very long value is folded and copies whole', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    const value = `${'a'.repeat(5000)}cuối`;
    render(
      <ReadTable>
        <ReadRow name="Cookie" value={value} />
      </ReadTable>,
    );
    expect(document.body).not.toHaveTextContent('cuối');
    await userEvent.click(screen.getByRole('button', { name: 'Copy value' }));
    expect(copy).toHaveBeenCalledWith(value);
    await userEvent.click(screen.getByRole('button', { name: /^Show all/ }));
    expect(document.body).toHaveTextContent('acuối');
  });

  it('an ordinary value shows at once, with no mask button', () => {
    row(false);
    expect(screen.getByText('Bearer abc')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Show value' })).not.toBeInTheDocument();
  });
});
