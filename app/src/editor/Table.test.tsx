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

describe('bảng tên và giá trị', () => {
  it('ô tích chung có ba trạng thái và bật tắt mọi dòng', async () => {
    const user = show({ name: 'a' }, { name: 'b', enabled: false });
    const all = screen.getByRole('checkbox', { name: 'Dùng mọi dòng' });
    expect(all).toHaveAttribute('aria-checked', 'mixed');
    await user.click(all);
    expect(rows.every((row) => row.enabled)).toBe(true);
    expect(all).toHaveAttribute('aria-checked', 'true');
    await user.click(all);
    expect(rows.some((row) => row.enabled)).toBe(false);
  });

  it('Enter đi từ tên sang giá trị rồi xuống dòng sau', async () => {
    const user = show();
    await user.type(cell('Tên, dòng 1'), 'page{Enter}');
    expect(cell('Giá trị, dòng 1')).toHaveFocus();
    await user.keyboard('2{Enter}');
    expect(cell('Tên, dòng 2')).toHaveFocus();
    expect(rows).toMatchObject([{ name: 'page', value: '2' }]);
  });

  it('Alt+mũi tên đổi chỗ dòng đang đứng', async () => {
    const user = show({ name: 'a' }, { name: 'b' });
    cell('Tên, dòng 1').focus();
    await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
    expect(names()).toEqual(['b', 'a']);
    // Dòng cuối không đẩy xuống dưới dòng trống được nữa.
    await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
    expect(names()).toEqual(['b', 'a']);
  });

  it('Mod+Backspace ở ô trống xóa dòng, và hoàn tác được', async () => {
    const user = show({ name: 'a', value: '1' }, { name: 'b', value: '' });
    cell('Giá trị, dòng 1').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    expect(names()).toEqual(['a', 'b']);
    cell('Giá trị, dòng 2').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    expect(names()).toEqual(['a']);
    await user.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    expect(names()).toEqual(['a', 'b']);
  });

  it('xóa dòng xong thì con trỏ sang dòng thế chỗ, cùng cột', async () => {
    const user = show({ name: 'a', value: '' }, { name: 'b', value: '2' });
    cell('Giá trị, dòng 1').focus();
    await user.keyboard('{Meta>}{Backspace}{/Meta}');
    await waitFor(() => expect(cell('Giá trị, dòng 1')).toHaveFocus());
    expect(cell('Giá trị, dòng 1')).toHaveValue('2');
    screen.getByRole('button', { name: 'Xóa b' }).focus();
    await user.keyboard('{Enter}');
    // Không còn dòng nào thì đứng ở dòng trống.
    await waitFor(() => expect(cell('Tên, dòng 1')).toHaveFocus());
  });

  it('bảng bị gỡ rồi dựng lại thì không còn nút hoàn tác, để chữ gõ sau không bị chép đè', async () => {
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
    await user.click(screen.getByRole('button', { name: 'Xóa cũ' }));
    await screen.findByRole('button', { name: 'Hoàn tác' });
    await user.click(screen.getByRole('button', { name: 'đổi mục' }));
    await user.click(screen.getByRole('button', { name: 'đổi mục' }));
    await user.type(cell('Tên, dòng 1'), 'mới');
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Hoàn tác' })).toBeNull());
    expect(names()).toEqual(['mới']);
  });

  it('dán a=1&b=2 vào ô tên trống thì thành hai dòng', async () => {
    const user = show();
    await user.click(cell('Tên, dòng 1'));
    await user.paste('page=1&size=20');
    expect(rows).toMatchObject([
      { name: 'page', value: '1' },
      { name: 'size', value: '20' },
    ]);
  });

  it('dán cả khối JSON thì giữ nguyên văn trong một ô, không tách thành dòng', async () => {
    const user = show();
    const json = '{\n  "id": 1,\n  "name": "Bưởi 🍊"\n}';
    await user.click(cell('Tên, dòng 1'));
    await user.paste(json);
    expect(rows).toMatchObject([{ name: json, value: '' }]);
  });
});
