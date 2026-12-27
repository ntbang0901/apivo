import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { MethodMenu } from './MethodMenu';

const open = async () => {
  await userEvent.click(screen.getByRole('button', { name: 'Method: GET' }));
  await screen.findByRole('menu');
};

it('gõ một method khác ngay trong menu rồi Enter là dùng, lần sau có sẵn', async () => {
  const onChange = vi.fn();
  const view = render(<MethodMenu method="GET" onChange={onChange} />);
  await open();
  expect(screen.getByRole('menuitemradio', { name: 'GET' })).toHaveAttribute(
    'aria-checked',
    'true',
  );
  await userEvent.type(screen.getByRole('textbox', { name: 'Method khác' }), 'purge{Enter}');
  expect(onChange).toHaveBeenCalledWith('PURGE');
  view.rerender(<MethodMenu method="PURGE" onChange={onChange} />);
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  await userEvent.click(screen.getByRole('button', { name: 'Method: PURGE' }));
  expect(await screen.findByRole('menuitemradio', { name: 'PURGE' })).toBeInTheDocument();
});

it('tên có ký tự không dùng được thì báo ngay tại ô, menu vẫn mở', async () => {
  const onChange = vi.fn();
  render(<MethodMenu method="GET" onChange={onChange} />);
  await open();
  await userEvent.type(screen.getByRole('textbox', { name: 'Method khác' }), 'có dấu{Enter}');
  expect(screen.getByRole('alert')).toHaveTextContent('Tên có ký tự không dùng được');
  expect(onChange).not.toHaveBeenCalled();
});

it('mũi tên xuống từ mục cuối vào ô gõ', async () => {
  render(<MethodMenu method="GET" onChange={() => {}} />);
  await open();
  await userEvent.keyboard('{End}');
  await waitFor(() => expect(screen.getAllByRole('menuitemradio').at(-1)).toHaveFocus());
  await userEvent.keyboard('{ArrowDown}');
  expect(screen.getByRole('textbox', { name: 'Method khác' })).toHaveFocus();
});
