import { act, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PreviewHeader } from '@/engine/api';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { type FakeEngine, fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { HeadersSection, useHeaderCount } from './HeadersSection';

let hasTyped = false;
let engine: FakeEngine;

const auto = (name: string, value: string, secret = false, replaces = false): PreviewHeader => ({
  name,
  value,
  secret,
  auto: true,
  replaces,
});

beforeEach(() => {
  const shop = {
    ...blankCollection('Cửa hàng'),
    headers: [blankField({ name: 'X-Client', value: 'web' })],
  };
  const { name, headers, auth, scripts, checks } = shop;
  engine = fakeEngine({
    'item.lineage': () => [
      {
        id: 'shop',
        kind: 'collection',
        name,
        headers,
        auth,
        scripts,
        checks,
        settings: blankSettings(),
      },
    ],
    'variables.visible': () => [],
    'request.preview': () => ({
      method: 'GET',
      url: 'https://a.test',
      headers: [
        auto('X-Client', 'web'),
        auto('Authorization', 'Bearer abc', true, hasTyped),
        auto('Host', 'a.test'),
      ],
      body: { text: '', masked: null, bytes: 0, truncated: false },
      shadowed: hasTyped ? [auto('Accept', '*/*')] : [],
      warnings: [],
      error: null,
    }),
  });
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...shop } },
    { id: 'list', parent: 'shop', open: true, doc: { kind: 'request', ...blankRequest() } },
  ]);
});

/** The button remembers its last press, so later tests may find the table already open. */
async function showAutomatic() {
  const button = await screen.findByRole('button', { name: /auto-generated/ });
  if (button.getAttribute('aria-expanded') === 'false') await userEvent.click(button);
}

describe('HeadersSection', () => {
  it('each header shows in one place only, and the auth header is masked', async () => {
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    const given = screen.getByRole('region', { name: 'Inherited' });
    expect(within(given).getByText('X-Client')).toBeVisible();
    expect(within(added).getByText('Host')).toBeVisible();
    expect(within(added).queryByText('X-Client')).not.toBeInTheDocument();
    expect(within(added).getByText('Authorization')).toBeVisible();
    expect(within(added).queryByText('Bearer abc')).not.toBeInTheDocument();
    expect(within(added).queryByText('Sent instead of the row you typed above')).toBeNull();
  });

  it('a typed header overridden by the Authorization section says which one is sent', async () => {
    hasTyped = true;
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    expect(within(added).getByText('Sent instead of the row you typed above')).toBeVisible();
    hasTyped = false;
  });

  it('a row overridden by a typed header is struck through, and others can be overridden into a row', async () => {
    hasTyped = true;
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    expect(within(added).getByText('Your row above is used instead')).toBeVisible();
    await userEvent.click(within(added).getByRole('button', { name: 'Override Host' }));
    const doc = docOf('list')?.doc;
    expect(doc?.kind === 'request' && doc.headers).toMatchObject([
      { name: 'Host', value: 'a.test' },
    ]);
    hasTyped = false;
  });

  it('the tab count counts every header to be sent, not only typed rows', async () => {
    const { result } = renderHook(() => useHeaderCount('list'));
    // Three headers the app adds or inherits from parents.
    await waitFor(() => expect(result.current).toBe(3));
    act(() =>
      editDoc<'request'>('list', {
        headers: [
          blankField({ name: 'Authorization', value: 'Basic x' }),
          blankField({ name: 'X-Shop', value: '1' }),
          blankField({ name: '', value: 'không có tên nên không gửi' }),
          { ...blankField({ name: 'X-Off', value: '1' }), enabled: false },
        ],
      }),
    );
    // Authorization both typed and set by the Authorization section: still one header.
    await waitFor(() => expect(result.current).toBe(4));
  });

  it('the tab count and the table wait for the same engine request', async () => {
    const Both = () => (
      <>
        <output>{useHeaderCount('list')}</output>
        <HeadersSection id="list" />
      </>
    );
    render(<Both />);
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent('3'));
    expect(engine.paramsOf('request.preview')).toHaveLength(1);
  });

  it('a rebuilt tab has its count from the first render and does not push the sections beside it', async () => {
    const first = renderHook(() => useHeaderCount('list'));
    await waitFor(() => expect(first.result.current).toBe(3));
    first.unmount();

    const seen: number[] = [];
    renderHook(() => seen.push(useHeaderCount('list')));
    expect(seen[0]).toBe(3);
  });

  it('the note about a typed row sits right under the table, before the added headers', async () => {
    editDoc<'request'>('list', { headers: [blankField({ name: 'X Sai', value: '1' })] });
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    const fix = screen.getByRole('button', { name: 'Fix it' });
    expect(fix.compareDocumentPosition(added)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });
});
