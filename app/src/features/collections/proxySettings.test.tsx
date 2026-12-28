import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import type { ParentLevel, SendSettings } from '@/engine/api';
import { blankSettings } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { ProxySettings } from './ProxySettings';

function start(settings: Partial<SendSettings> = {}, levels: ParentLevel[] = []) {
  fakeEngine({});
  fillWorld();
  const kept = { settings: { ...blankSettings(), ...settings } };
  function Form() {
    const [now, setNow] = useState(kept.settings);
    kept.settings = now;
    return (
      <ProxySettings id="shop" settings={now} levels={levels} variables={[]} onChange={setNow} />
    );
  }
  render(<Form />);
  return kept;
}

it('mặc định theo cấp trên, chọn proxy riêng thì hiện chỗ ghi địa chỉ', async () => {
  const kept = start();
  const choice = screen.getByRole('combobox', { name: 'Proxy cho request bên trong' });
  expect(choice).toHaveTextContent('Theo cài đặt của app');
  await userEvent.click(choice);
  // The list opens on the next frame, which a busy machine delivers late.
  await userEvent.click(await screen.findByRole('option', { name: 'Proxy riêng' }));
  await userEvent.type(screen.getByRole('combobox', { name: 'Địa chỉ proxy' }), 'p.test:3128');
  expect(kept.settings.proxy).toEqual({ mode: 'custom', url: 'p.test:3128' });
});

it('chọn thử cách khác rồi quay lại thì địa chỉ đã gõ còn nguyên', async () => {
  const proxy = { mode: 'custom', url: 'p.test:3128', username: 'an' } as const;
  const kept = start({ proxy });
  const choice = screen.getByRole('combobox', { name: 'Proxy cho request bên trong' });
  for (const name of ['Không dùng proxy', 'Theo cài đặt của app', 'Proxy riêng']) {
    await userEvent.click(choice);
    await userEvent.click(await screen.findByRole('option', { name }));
  }
  expect(kept.settings.proxy).toEqual(proxy);
});

it('mật khẩu ghi thẳng thì nhắc cất vào biến bí mật, ghi bằng biến thì thôi', () => {
  start({ proxy: { mode: 'custom', url: 'p.test', username: 'an', password: 'abc' } });
  const warning = screen.getByRole('status');
  expect(warning).toHaveTextContent('nằm trong file của workspace');
  expect(within(warning).getByRole('button', { name: 'Cất vào biến bí mật' })).toBeEnabled();
});

it('nói đang theo proxy riêng của cấp nào', () => {
  start({}, [
    {
      id: 'shop',
      name: 'Bán lẻ',
      settings: { ...blankSettings(), proxy: { mode: 'direct' } },
      auth: null,
      headers: [],
    } as unknown as ParentLevel,
  ]);
  expect(screen.getByRole('combobox', { name: 'Proxy cho request bên trong' })).toHaveTextContent(
    'Theo Bán lẻ: không dùng proxy',
  );
});

it('mật khẩu gõ liền trong địa chỉ proxy của cấp trên không hiện ở cấp dưới', () => {
  const level = (url: string) =>
    ({
      id: 'shop',
      name: 'Bán lẻ',
      settings: { ...blankSettings(), proxy: { mode: 'custom', url } },
    }) as unknown as ParentLevel;
  start({}, [level('http://an:m@t.khau@p.test:3128')]);
  expect(screen.getByRole('combobox', { name: 'Proxy cho request bên trong' })).toHaveTextContent(
    /^Theo Bán lẻ: http:\/\/p\.test:3128$/,
  );
});
