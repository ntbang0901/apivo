import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, test } from 'vitest';
import { Segmented } from './Toggle';

function Sample() {
  const [value, setValue] = useState('a');
  const options = ['a', 'b', 'c'].map((one) => ({ value: one, label: one }));
  return <Segmented label="Chọn" value={value} options={options} onChange={setValue} />;
}

test('mũi tên sang ô kế bên và chọn luôn, tới cuối thì vòng lại; Tab chỉ dừng một lần', async () => {
  render(<Sample />);
  const chosen = () => screen.getByRole('radio', { checked: true });
  await userEvent.tab();
  expect(chosen()).toHaveFocus();
  await userEvent.keyboard('{ArrowRight}{ArrowRight}');
  expect(chosen()).toHaveTextContent('c');
  await userEvent.keyboard('{ArrowDown}');
  expect(chosen()).toHaveTextContent('a');
  expect(chosen()).toHaveFocus();
  await userEvent.tab();
  expect(document.body).toHaveFocus();
});
