import { render, screen } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import { DotenvFields } from './DotenvFields';

const variables = Array.from({ length: 2000 }, (_, at) => ({
  name: `BIEN_${at}`,
  value: String(at),
  secret: false,
}));

test('file .env hàng nghìn biến thì chỉ vẽ những dòng gần chỗ đang xem', () => {
  render(
    <div data-scroll>
      <DotenvFields
        choice={{ name: 'env', variables, watch: false }}
        path={null}
        onChange={vi.fn()}
      />
    </div>,
  );

  expect(screen.getByDisplayValue('BIEN_0')).toBeInTheDocument();
  expect(screen.getAllByRole('textbox', { name: /^Tên, dòng/ }).length).toBeLessThan(100);
});
