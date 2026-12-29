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

/** Nút nhớ lần bấm trước nên test sau có thể đã thấy bảng mở sẵn. */
async function showAutomatic() {
  const button = await screen.findByRole('button', { name: /auto-generated/ });
  if (button.getAttribute('aria-expanded') === 'false') await userEvent.click(button);
}

describe('HeadersSection', () => {
  it('mỗi header chỉ hiện ở một nơi, và header đăng nhập bị che', async () => {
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

  it('header đã gõ mà mục Xác thực đặt đè thì nói rõ cái nào được gửi', async () => {
    hasTyped = true;
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    expect(within(added).getByText('Sent instead of the row you typed above')).toBeVisible();
    hasTyped = false;
  });

  it('dòng bị header gõ tay đè thì gạch đi, header khác ghi đè được thành một dòng', async () => {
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

  it('số trên tab đếm mọi header sẽ được gửi, không chỉ dòng gõ tay', async () => {
    const { result } = renderHook(() => useHeaderCount('list'));
    // Ba header app tự thêm hay nhận từ cấp trên.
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
    // Authorization vừa gõ tay vừa do mục Xác thực đặt: vẫn là một header.
    await waitFor(() => expect(result.current).toBe(4));
  });

  it('số trên tab và bảng cùng chờ một lượt hỏi phần ruột', async () => {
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

  it('lời nhắc về dòng gõ tay đứng ngay dưới bảng, trước các header tự thêm', async () => {
    editDoc<'request'>('list', { headers: [blankField({ name: 'X Sai', value: '1' })] });
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'Added by the app when sending' });
    const fix = screen.getByRole('button', { name: 'Fix it' });
    expect(fix.compareDocumentPosition(added)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });
});
