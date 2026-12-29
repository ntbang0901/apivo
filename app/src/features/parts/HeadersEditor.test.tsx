import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { HeadersEditor } from './HeadersEditor';

it('typing a header name suggests common ones, and choosing fills it', async () => {
  fakeEngine({ 'variables.dynamic': () => [] });
  fillWorld();
  let rows: Field[] = [];
  function Form() {
    const [now, setNow] = useState<Field[]>([]);
    rows = now;
    return <HeadersEditor rows={now} onChange={setNow} variables={[]} inherited={[]} />;
  }
  render(<Form />);
  const [name] = screen.getAllByRole('combobox');
  if (!name) throw new Error('không thấy ô tên');
  await userEvent.type(name, 'content-ty');
  await userEvent.keyboard('{Enter}');
  expect(rows.map((row) => row.name)).toEqual(['Content-Type']);
});

it('a mistyped name is questioned and fixed in one click, a row without a name is pointed out', async () => {
  fakeEngine({ 'variables.dynamic': () => [] });
  fillWorld();
  let rows: Field[] = [];
  function Form() {
    const [now, setNow] = useState<Field[]>([
      { name: 'Conten-Type', value: 'text/csv', description: '', enabled: true },
      { name: '', value: 'x', description: '', enabled: true },
      { name: 'Athorization', value: 'x', description: '', enabled: false },
    ]);
    rows = now;
    return <HeadersEditor rows={now} onChange={setNow} variables={[]} inherited={[]} />;
  }
  render(<Form />);
  expect(screen.getByText(/very close to Content-Type/)).toBeVisible();
  expect(screen.getByText('Row 2: This row has a value but no header name.')).toBeVisible();
  // A disabled row is not sent, so it needs no warning yet.
  expect(screen.queryByText(/Authorization/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
  expect(rows[0]).toMatchObject({ name: 'Content-Type', value: 'text/csv' });
  expect(screen.queryByText(/very close/)).toBeNull();
});
