import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { fakeEngine } from '../../../../../tests/engine';
import type { Body } from '../useBody';
import { ValueFoot } from './ValueFoot';

it('đường dẫn hiện ra sau thì nút bên cạnh vẫn đứng yên, để đang bấm không bị hụt', async () => {
  fakeEngine({ 'response.at': () => ({ path: ['items', 1, 'id'] }) as never });
  const body = { wanted: { view: {}, xpath: null } } as unknown as Body;
  render(<ValueFoot body={body} place={{ line: 1, column: 1 }} menu={() => []} lines={9} />);
  const button = screen.getByRole('button', { name: 'Làm gì với chỗ này' });
  expect(button.parentElement?.firstElementChild).toBe(button);
  await screen.findByRole('button', { name: 'Đường dẫn $.items[1].id' });
  expect(button.parentElement?.firstElementChild).toBe(button);
});
