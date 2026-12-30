import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { Markdown } from './Markdown';

it('is there at once when another document was shown before, so a list of them does not jump', async () => {
  const { unmount } = render(<Markdown source="The *first* one" />);
  expect(await screen.findByText('first')).toBeVisible();
  unmount();
  render(<Markdown source="The *second* one" />);
  expect(screen.getByText('second')).toBeVisible();
});
