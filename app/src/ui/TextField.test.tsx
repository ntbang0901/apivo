import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import { NumberField } from './TextField';

it('a number field leaves typing alone and only reports usable numbers', async () => {
  const seen: (number | null)[] = [];
  function Size() {
    const [size, setSize] = useState(12);
    const change = (next: number | null) => {
      seen.push(next);
      setSize(next ?? 12);
    };
    return <NumberField label="Cỡ chữ" value={size} min={6} max={40} onChange={change} />;
  }
  render(<Size />);
  const field = screen.getByRole('textbox', { name: 'Cỡ chữ' });
  await userEvent.clear(field);
  expect(field).toHaveValue('');
  await userEvent.type(field, '14x');
  expect(field).toHaveValue('14');
  expect(seen).toEqual([null, 14]);
  await userEvent.type(field, '0');
  expect(field).toHaveValue('40');
  await userEvent.clear(field);
  await userEvent.type(field, '2');
  await userEvent.tab();
  expect(field).toHaveValue('12');
});

it('a number field does not accept more than the engine can hold', async () => {
  const seen: (number | null)[] = [];
  render(<NumberField label="Đợi" value={null} onChange={(next) => seen.push(next)} />);
  await userEvent.type(screen.getByRole('textbox', { name: 'Đợi' }), '99999999999');
  expect(seen.at(-1)).toBe(4_294_967_295);
});
