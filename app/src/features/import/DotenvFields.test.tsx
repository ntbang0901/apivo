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

test('a .env file with thousands of variables draws only rows near the view', () => {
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
  expect(screen.getAllByRole('textbox', { name: /^Name, row/ }).length).toBeLessThan(100);
});

test('removing a row keeps the shown value with its own variable, not leaking to another', async () => {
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
      .getAllByRole('textbox', { name: /^Name, row/ })
      .map((input, at) => [
        (input as HTMLInputElement).value,
        screen.getByLabelText(`Value, row ${at + 1}`).getAttribute('type'),
      ]);
  await userEvent.click(screen.getAllByRole('button', { name: 'Show value' })[1] as HTMLElement);
  await userEvent.click(screen.getByRole('button', { name: 'Delete mot' }));
  expect(kindOf()).toEqual([
    ['hai', 'text'],
    ['ba', 'password'],
  ]);
});
