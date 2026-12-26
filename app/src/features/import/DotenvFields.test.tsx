import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, test, vi } from 'vitest';
import type { DotenvChoice } from '@/engine/api';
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

test('bỏ một dòng thì giá trị đang xem vẫn là của đúng biến đó, không lộ sang biến khác', async () => {
  function Env() {
    const [choice, setChoice] = useState<DotenvChoice>({
      name: 'env',
      variables: ['mot', 'hai', 'ba'].map((name) => ({
        name,
        value: `giá trị ${name}`,
        secret: true,
      })),
      watch: false,
    });
    return <DotenvFields choice={choice} path={null} onChange={setChoice} />;
  }
  render(
    <div data-scroll>
      <Env />
    </div>,
  );
  const kindOf = () =>
    screen
      .getAllByRole('textbox', { name: /^Tên, dòng/ })
      .map((input, at) => [
        (input as HTMLInputElement).value,
        screen.getByLabelText(`Giá trị, dòng ${at + 1}`).getAttribute('type'),
      ]);
  await userEvent.click(screen.getAllByRole('button', { name: 'Hiện giá trị' })[1] as HTMLElement);
  await userEvent.click(screen.getByRole('button', { name: 'Xóa mot' }));
  expect(kindOf()).toEqual([
    ['hai', 'text'],
    ['ba', 'password'],
  ]);
});
