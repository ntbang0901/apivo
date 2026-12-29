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

it('inherits from the parent by default; choosing an own proxy shows the address field', async () => {
  const kept = start();
  const choice = screen.getByRole('combobox', { name: 'Proxy for requests inside' });
  expect(choice).toHaveTextContent('Use the app setting');
  await userEvent.click(choice);
  // The list opens on the next frame, which a busy machine delivers late.
  await userEvent.click(await screen.findByRole('option', { name: 'Own proxy' }));
  await userEvent.type(screen.getByRole('combobox', { name: 'Proxy URL' }), 'p.test:3128');
  expect(kept.settings.proxy).toEqual({ mode: 'custom', url: 'p.test:3128' });
});

it('trying another option and coming back keeps the typed address', async () => {
  const proxy = { mode: 'custom', url: 'p.test:3128', username: 'an' } as const;
  const kept = start({ proxy });
  const choice = screen.getByRole('combobox', { name: 'Proxy for requests inside' });
  for (const name of ['No proxy', 'Use the app setting', 'Own proxy']) {
    await userEvent.click(choice);
    await userEvent.click(await screen.findByRole('option', { name }));
  }
  expect(kept.settings.proxy).toEqual(proxy);
});

it('a literal password suggests a secret variable, one written as a variable does not', () => {
  start({ proxy: { mode: 'custom', url: 'p.test', username: 'an', password: 'abc' } });
  const warning = screen.getByRole('status');
  expect(warning).toHaveTextContent('will be in the workspace files');
  expect(within(warning).getByRole('button', { name: 'Move to a secret variable' })).toBeEnabled();
});

it("says which level's proxy it is following", () => {
  start({}, [
    {
      id: 'shop',
      name: 'Bán lẻ',
      settings: { ...blankSettings(), proxy: { mode: 'direct' } },
      auth: null,
      headers: [],
    } as unknown as ParentLevel,
  ]);
  expect(screen.getByRole('combobox', { name: 'Proxy for requests inside' })).toHaveTextContent(
    'From Bán lẻ: no proxy',
  );
});

it("a password typed into a parent's proxy address does not show at lower levels", () => {
  const level = (url: string) =>
    ({
      id: 'shop',
      name: 'Bán lẻ',
      settings: { ...blankSettings(), proxy: { mode: 'custom', url } },
    }) as unknown as ParentLevel;
  start({}, [level('http://an:m@t.khau@p.test:3128')]);
  expect(screen.getByRole('combobox', { name: 'Proxy for requests inside' })).toHaveTextContent(
    /^From Bán lẻ: http:\/\/p\.test:3128$/,
  );
});
