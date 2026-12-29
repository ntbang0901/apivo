import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { ContextMenu } from './Menu';

it('the right click changes what is inside first, then the menu builds its list', async () => {
  let chosen = '';
  render(
    <ContextMenu items={() => [{ label: 'Sao chép', disabled: !chosen, onSelect: () => {} }]}>
      <div>
        <p
          ref={(text) => {
            text?.addEventListener('contextmenu', () => {
              chosen = 'phở';
            });
          }}
        >
          phở bò
        </p>
      </div>
    </ContextMenu>,
  );
  fireEvent.contextMenu(screen.getByText('phở bò'));
  const copy = await screen.findByRole('menuitem', { name: 'Sao chép' });
  expect(copy).not.toHaveAttribute('aria-disabled', 'true');
});
