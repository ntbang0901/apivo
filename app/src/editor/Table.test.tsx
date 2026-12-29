import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { blankField } from '@/state/blank';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../tests/engine';
import { FieldTable } from './FieldTable';

let rows: Field[] = [];

function Editor({ start }: { start: Field[] }) {
  const [value, setValue] = useState(start);
  rows = value;
  return (
    <>
      <FieldTable label="Params" rows={value} onChange={setValue} variables={[]} />
      <ToastHost />
    </>
  );
}

function show(...start: Partial<Field>[]) {
  fakeEngine({ 'variables.dynamic': () => [] });
  render(<Editor start={start.map((row) => blankField(row))} />);
  return userEvent.setup();
}

const cell = (name: string) => screen.getByRole('combobox', { name });
const names = () => rows.map((row) => row.name);

describe('the name and value table', () => {
  it('the header checkbox has three states and toggles every row', async () => {
    const user = show({ name: 'a' }, { name: 'b', enabled: false });
    const all = screen.getByRole('checkbox', { name: 'Use all rows' });
    expect(all).toHaveAttribute('aria-checked', 'mixed');
    await user.click(all);
    expect(rows.every((row) => row.enabled)).toBe(true);
    expect(all).toHaveAttribute('aria-checked', 'true');
    await user.click(all);
    expect(rows.some((row) => row.enabled)).toBe(false);
  });

  it('Enter goes from name to value, then to the next row', async () => {
    const user = show();
    await user.type(cell('Name, row 1'), 'page{Enter}');
    expect(cell('Value, row 1')).toHaveFocus();
    await user.keyboard('2{Enter}');
    expect(cell('Name, row 2')).toHaveFocus();
    expect(rows).toMatchObject([{ name: 'page', value: '2' }]);
  });

  it('Alt+arrow moves the current row', async () => {
    const user = show({ name: 'a' }, { name: 'b' });
    cell('Name, row 1').focus();
    await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
    expect(names()).toEqual(['b', 'a']);
    // The last row cannot be pushed below the blank row.
    await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
    expect(names()).toEqual(['b', 'a']);
  });

  it('Mod+Backspace in an empty cell removes the row, and it can be undone', async () => {
    const user = show({ name: 'a', value: '1' }, { name: 'b', value: '' });
    cell('Value, row 1').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    expect(names()).toEqual(['a', 'b']);
    cell('Value, row 2').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    expect(names()).toEqual(['a']);
    await user.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(names()).toEqual(['a', 'b']);
  });

  it('after removing a row the cursor moves to the row that takes its place, same column', async () => {
    const user = show({ name: 'a', value: '' }, { name: 'b', value: '2' });
    cell('Value, row 1').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    await waitFor(() => expect(cell('Value, row 1')).toHaveFocus());
    expect(cell('Value, row 1')).toHaveValue('2');
    screen.getByRole('button', { name: 'Delete b' }).focus();
    await user.keyboard('{Enter}');
    // With no rows left it stays on the blank row.
    await waitFor(() => expect(cell('Name, row 1')).toHaveFocus());
  });

  it('a table removed and rebuilt has no undo button, so later typing is not overwritten', async () => {
    fakeEngine({ 'variables.dynamic': () => [] });
    function Switching() {
      const [value, setValue] = useState([blankField({ name: 'cũ' })]);
      const [shown, setShown] = useState(true);
      rows = value;
      return (
        <>
          {shown && <FieldTable label="Params" rows={value} onChange={setValue} variables={[]} />}
          <button type="button" onClick={() => setShown(!shown)}>
            đổi mục
          </button>
          <ToastHost />
        </>
      );
    }
    render(<Switching />);
    const user = userEvent.setup();
    await user.click(screen.getByRole('button', { name: 'Delete cũ' }));
    await screen.findByRole('button', { name: 'Undo' });
    await user.click(screen.getByRole('button', { name: 'đổi mục' }));
    await user.click(screen.getByRole('button', { name: 'đổi mục' }));
    await user.type(cell('Name, row 1'), 'mới');
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull());
    expect(names()).toEqual(['mới']);
  });

  it('pasting a=1&b=2 into an empty name cell makes two rows', async () => {
    const user = show();
    await user.click(cell('Name, row 1'));
    await user.paste('page=1&size=20');
    expect(rows).toMatchObject([
      { name: 'page', value: '1' },
      { name: 'size', value: '20' },
    ]);
  });

  it('pasting a whole JSON block keeps it as is in one cell, without splitting into rows', async () => {
    const user = show();
    const json = '{\n  "id": 1,\n  "name": "Bưởi 🍊"\n}';
    await user.click(cell('Name, row 1'));
    await user.paste(json);
    expect(rows).toMatchObject([{ name: json, value: '' }]);
  });
});
