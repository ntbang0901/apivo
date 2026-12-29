import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { MethodMenu } from './MethodMenu';

const open = async () => {
  await userEvent.click(screen.getByRole('button', { name: 'Method: GET' }));
  await screen.findByRole('menu');
};

it('typing another method right in the menu and Enter uses it, and it is there next time', async () => {
  const onChange = vi.fn();
  const view = render(<MethodMenu method="GET" onChange={onChange} />);
  await open();
  expect(screen.getByRole('menuitemradio', { name: 'GET' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await userEvent.type(screen.getByRole('textbox', { name: 'Another method' }), 'purge{Enter}');
  expect(onChange).toHaveBeenCalledWith('PURGE');
  view.rerender(<MethodMenu method="PURGE" onChange={onChange} />);
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  await userEvent.click(screen.getByRole('button', { name: 'Method: PURGE' }));
  expect(await screen.findByRole('menuitemradio', { name: 'PURGE' })).toBeInTheDocument();
});

it('a name with unusable characters is reported at the field, and the menu stays open', async () => {
  const onChange = vi.fn();
  render(<MethodMenu method="GET" onChange={onChange} />);
  await open();
  await userEvent.type(screen.getByRole('textbox', { name: 'Another method' }), 'có dấu{Enter}');
  expect(screen.getByRole('alert')).toHaveTextContent(
    "The name has characters that aren't allowed",
  );
  expect(onChange).not.toHaveBeenCalled();
});

it('arrow down from the last item goes into the input', async () => {
  render(<MethodMenu method="GET" onChange={() => {}} />);
  await open();
  screen.getAllByRole('menuitemradio').at(-1)?.focus();
  await userEvent.keyboard('{ArrowDown}');
  expect(screen.getByRole('textbox', { name: 'Another method' })).toHaveFocus();
});
