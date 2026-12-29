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

/**
 * The fake store does exactly what the interface relies on: overwrite by position, and reject values with
 * semicolons.
 */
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

const value = (name: string) => screen.findByRole('textbox', { name: `Value of ${name}` });

describe('kho cookie', () => {
  it('a store with thousands of cookies draws only the rows near the view', async () => {
    jar = Array.from({ length: 2000 }, (_, index) => cookieOf('a.test', `c${index}`));
    open();
    await value('c0');
    expect(screen.getAllByRole('row').length).toBeLessThan(100);
  });

  it('a bad value is reported at the field and keeps the typed text, Esc restores the old value', async () => {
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

  it("editing one field keeps the other fields' newest values from the store", async () => {
    const engine = open();
    await value('sid');
    // A response just reset the value while the screen still shows the old one.
    jar = jar.map((one) => (one.name === 'sid' ? { ...one, value: 'moi' } : one));
    await userEvent.click(screen.getByRole('checkbox', { name: 'Secure for sid' }));
    await waitFor(async () => expect(await value('sid')).toHaveValue('moi'));
    expect(engine.paramsOf('cookies.put')[0]?.cookie).toMatchObject({ value: 'moi', secure: true });
  });

  it('pressing Enter to change the expiry keeps focus in that field', async () => {
    open();
    const cell = await screen.findByRole('button', { name: 'Expiry of sid' });
    expect(cell).toHaveTextContent('Session');
    await userEvent.click(cell);
    const input = screen.getByLabelText('Expiry of sid');
    await userEvent.type(input, '2099-01-02T03:04{Enter}');
    const after = await screen.findByRole('button', { name: 'Expiry of sid' });
    expect(after).toHaveTextContent('1/2/2099');
    await waitFor(() => expect(after).toHaveFocus());
  });

  it('an expired cookie says so in words', async () => {
    open();
    await value('cu');
    expect(screen.getByRole('button', { name: 'Expiry of cu' })).toHaveTextContent('Expired');
  });

  it('moving between domains and deleting a whole domain by keyboard, then undo', async () => {
    const engine = open();
    await value('sid');
    screen.getByRole('listbox', { name: 'Domain' }).focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(await value('lang')).toBeVisible();
    await userEvent.keyboard('{ArrowUp}{Delete}');
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(screen.getByRole('region', { name: 'b.test' })).toBeVisible();
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    const [undo] = engine.paramsOf('cookies.restore');
    expect(undo?.cookies.map(({ name }) => name)).toEqual(['sid', 'cu']);
  });

  it('adding a cookie for a domain with accents goes to exactly that domain', async () => {
    jar = [];
    open();
    await userEvent.click(await screen.findByRole('button', { name: 'Add cookie' }));
    const dialog = within(await screen.findByRole('dialog'));
    await userEvent.type(dialog.getByRole('textbox', { name: 'Domain' }), 'Cửa-Hàng.test');
    await userEvent.type(dialog.getByRole('textbox', { name: 'Name' }), 'a');
    await userEvent.click(dialog.getByRole('button', { name: 'Add' }));
    expect(await screen.findByText('Added cookie “a”')).toBeVisible();
    expect(useCookieDomain.getState().domain).toMatch(/^xn--/);
  });

  it('turning the store off right here spells out the consequences', async () => {
    open();
    await userEvent.click(
      await screen.findByRole('checkbox', { name: 'Use the cookie jar when sending' }),
    );
    expect(useSettings.getState().send.useCookies).toBe(false);
    expect(screen.getByText(/Off: these cookies aren't sent/)).toBeVisible();
  });
});
