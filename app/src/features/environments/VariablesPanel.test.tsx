import { render, screen, within } from '@testing-library/react';
import { expect, it } from 'vitest';
import type { ParentLevel, ProxyChoice } from '@/engine/api';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { VariablesPanel } from './VariablesPanel';

const level = (name: string, proxy?: ProxyChoice) =>
  ({
    id: name,
    kind: 'folder',
    name,
    headers: [],
    auth: null,
    settings: { ...blankSettings(), ...(proxy && { proxy }) },
  }) as unknown as ParentLevel;

const through = (url: string): ProxyChoice => ({
  mode: 'custom',
  url,
  username: 'an',
  password: '{{key}}',
});

function open(...levels: ParentLevel[]) {
  fakeEngine({ 'item.lineage': () => levels });
  const request = blankRequest({ name: 'Orders', url: 'https://{{host}}/orders' });
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...blankCollection('Shop') } },
    { id: 'orders', doc: { kind: 'request', ...request }, parent: 'shop', open: true },
  ]);
  render(<VariablesPanel tab={{ type: 'item', id: 'orders' }} />);
}

const used = () => within(screen.getByRole('region', { name: 'Used by this request' }));

it("a variable in a parent's own proxy is also a variable this request uses", async () => {
  open(level('Trong'), level('Ngoài', through('http://{{proxy-host}}:3128')));
  expect(await used().findByText('proxy-host')).toBeVisible();
  expect(used().getByText('key')).toBeVisible();
  expect(used().getByText('3 need a value')).toBeVisible();
});

it('when a nearer level does not go through a proxy, variables of the outer proxy do not count', async () => {
  const inner = level('Trong', { mode: 'direct' });
  open(
    { ...inner, headers: [blankField({ name: 'X-Shop', value: '{{shop-id}}' })] },
    level('Ngoài', through('http://{{proxy-host}}:3128')),
  );
  expect(await used().findByText('shop-id')).toBeVisible();
  expect(used().queryByText('proxy-host')).toBeNull();
});
