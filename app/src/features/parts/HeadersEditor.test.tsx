import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { HeadersEditor } from './HeadersEditor';

it('gõ tên header thì gợi ý tên thông dụng, chọn là điền đủ', async () => {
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

it('tên gõ nhầm thì hỏi và sửa một chạm, dòng thiếu tên thì nói ra', async () => {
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
  expect(screen.getByText('Line 2: This row has a value but no header name.')).toBeVisible();
  // Dòng đang tắt không được gửi nên chưa cần nhắc.
  expect(screen.queryByText(/Authorization/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
  expect(rows[0]).toMatchObject({ name: 'Content-Type', value: 'text/csv' });
  expect(screen.queryByText(/very close/)).toBeNull();
});
