import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { fakeEngine } from '../../../../../tests/engine';
import type { Body } from '../useBody';
import { ValueFoot } from './ValueFoot';

it('đường dẫn hiện ra sau thì nút bên cạnh vẫn đứng yên, để đang bấm không bị hụt', async () => {
  fakeEngine({ 'response.at': () => ({ path: ['items', 1, 'id'] }) as never });
  const body = { wanted: { view: {}, xpath: null } } as unknown as Body;
  const place = { line: 1, column: 1 };
  render(<ValueFoot id="a" body={body} place={place} menu={() => []} lines={9} />);
  const button = screen.getByRole('button', { name: 'Chép giá trị' });
  const at = () => [...(button.parentElement?.children ?? [])].indexOf(button);
  const before = at();
  await screen.findByText('$.items[1].id');
  expect(at()).toBe(before);
});
