import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { CookieView } from '@/engine/api';
import { useSettings } from '@/state/settings';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { cookieOf } from '../../../tests/cookies';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { useCookieDomain } from '../parts/cookies';
import { CookiesTab } from './CookiesTab';
import { keyOf } from './domains';
import { useJar } from './state';

let jar: CookieView[];

/** Kho giả làm đúng những gì giao diện dựa vào: ghi đè theo chỗ, và chê giá trị có dấu chấm phẩy. */
function open() {
  const engine = fakeEngine({
    'cookies.list': () => jar,
    'cookies.put': ({ cookie, replaces }) => {
      if (cookie.value.includes(';')) return { field: 'value', message: 'giá trị có dấu ;' };
      const old = keyOf(replaces ?? cookie);
      jar = [...jar.filter((one) => keyOf(one) !== old), { ...cookie, created: 0 }];
      return null;
    },
    'cookies.remove': ({ slots }) => {
      const gone = slots.map(keyOf);
      const removed = jar.filter((one) => gone.includes(keyOf(one)));
      jar = jar.filter((one) => !gone.includes(keyOf(one)));
      return removed;
    },
  });
  fillWorld();
  render(
    <>
      <CookiesTab />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return engine;
}

beforeEach(() => {
  useJar.setState({ cookies: null, problem: null });
  useCookieDomain.setState({ domain: null });
  jar = [
    cookieOf('a.test', 'sid'),
    cookieOf('a.test', 'cu', { expires: 1000 }),
    cookieOf('b.test', 'lang'),
  ];
});

const value = (name: string) => screen.findByRole('textbox', { name: `Giá trị của ${name}` });

describe('kho cookie', () => {
  it('kho có hàng nghìn cookie thì chỉ vẽ những dòng gần chỗ đang xem', async () => {
    jar = Array.from({ length: 2000 }, (_, index) => cookieOf('a.test', `c${index}`));
    open();
    await value('c0');
    expect(screen.getAllByRole('row').length).toBeLessThan(100);
  });

  it('giá trị sai thì báo ngay tại ô và giữ chữ vừa gõ, Esc trả về giá trị cũ', async () => {
    open();
    const cell = await value('sid');
    await userEvent.clear(cell);
    await userEvent.type(cell, 'a;b{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent('Giá trị có dấu ;');
    expect(cell).toHaveValue('a;b');
    expect(cell).toBeInvalid();
    await userEvent.type(cell, '{Escape}');
    expect(cell).toHaveValue('gia-tri-sid');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('sửa một ô thì các ô khác giữ giá trị mới nhất trong kho', async () => {
    const engine = open();
    await value('sid');
    // Một response vừa đặt lại giá trị trong lúc màn hình còn hiện giá trị cũ.
    jar = jar.map((one) => (one.name === 'sid' ? { ...one, value: 'moi' } : one));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Secure của sid' }));
    await waitFor(async () => expect(await value('sid')).toHaveValue('moi'));
    expect(engine.paramsOf('cookies.put')[0]?.cookie).toMatchObject({ value: 'moi', secure: true });
  });

  it('bấm Enter để đổi hạn thì con trỏ ở lại ô đó', async () => {
    open();
    const cell = await screen.findByRole('button', { name: 'Hết hạn của sid' });
    expect(cell).toHaveTextContent('Theo phiên');
    await userEvent.click(cell);
    const input = screen.getByLabelText('Hết hạn của sid');
    await userEvent.type(input, '2099-01-02T03:04{Enter}');
    const after = await screen.findByRole('button', { name: 'Hết hạn của sid' });
    expect(after).toHaveTextContent('2/1/2099');
    await waitFor(() => expect(after).toHaveFocus());
  });

  it('cookie đã hết hạn được ghi rõ bằng chữ', async () => {
    open();
    await value('cu');
    expect(screen.getByRole('button', { name: 'Hết hạn của cu' })).toHaveTextContent('Đã hết hạn');
  });

  it('đi giữa các tên miền và xóa cả tên miền bằng bàn phím, rồi hoàn tác', async () => {
    const engine = open();
    await value('sid');
    screen.getByRole('listbox', { name: 'Tên miền' }).focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(await value('lang')).toBeVisible();
    await userEvent.keyboard('{ArrowUp}{Delete}');
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(screen.getByRole('region', { name: 'b.test' })).toBeVisible();
    await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
    const [undo] = engine.paramsOf('cookies.restore');
    expect(undo?.cookies.map(({ name }) => name)).toEqual(['sid', 'cu']);
  });

  it('thêm cookie cho tên miền có dấu thì tới đúng tên miền đó', async () => {
    jar = [];
    open();
    await userEvent.click(await screen.findByRole('button', { name: 'Thêm cookie' }));
    const dialog = within(await screen.findByRole('dialog'));
    await userEvent.type(dialog.getByRole('textbox', { name: 'Tên miền' }), 'Cửa-Hàng.test');
    await userEvent.type(dialog.getByRole('textbox', { name: 'Tên' }), 'a');
    await userEvent.click(dialog.getByRole('button', { name: 'Thêm' }));
    expect(await screen.findByText('Đã thêm cookie “a”')).toBeVisible();
    expect(useCookieDomain.getState().domain).toMatch(/^xn--/);
  });

  it('tắt kho ngay tại đây thì nói rõ hậu quả', async () => {
    open();
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Dùng kho cookie khi gửi' }));
    expect(useSettings.getState().send.useCookies).toBe(false);
    expect(screen.getByText(/Đang tắt: cookie ở đây không được gửi/)).toBeVisible();
  });
});
