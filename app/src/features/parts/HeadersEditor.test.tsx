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
