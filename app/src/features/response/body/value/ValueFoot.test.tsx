import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { fakeEngine } from '../../../../../tests/engine';
import type { Body } from '../useBody';
import { ValueFoot } from './ValueFoot';

it('a path appearing later does not move the button beside it, so a click in progress does not miss', async () => {
  fakeEngine({ 'response.at': () => ({ path: ['items', 1, 'id'] }) as never });
  const body = { wanted: { view: {}, xpath: null } } as unknown as Body;
  const place = { line: 1, column: 1 };
  render(<ValueFoot id="a" body={body} place={place} menu={() => []} lines={9} />);
  const button = screen.getByRole('button', { name: 'Copy value' });
  const at = () => [...(button.parentElement?.children ?? [])].indexOf(button);
  const before = at();
  await screen.findByText('$.items[1].id');
  expect(at()).toBe(before);
});
