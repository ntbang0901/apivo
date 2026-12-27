import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PreviewHeader } from '@/engine/api';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
import { docOf } from '@/state/docs';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { HeadersSection } from './HeadersSection';

let hasTyped = false;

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
  fakeEngine({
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
  const button = await screen.findByRole('button', { name: /header tự thêm/ });
  if (button.getAttribute('aria-expanded') === 'false') await userEvent.click(button);
}

describe('HeadersSection', () => {
  it('mỗi header chỉ hiện ở một nơi, và header đăng nhập bị che', async () => {
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'App tự thêm khi gửi' });
    const given = screen.getByRole('region', { name: 'Nhận từ cấp trên' });
    expect(within(given).getByText('X-Client')).toBeVisible();
    expect(within(added).getByText('Host')).toBeVisible();
    expect(within(added).queryByText('X-Client')).not.toBeInTheDocument();
    expect(within(added).getByText('Authorization')).toBeVisible();
    expect(within(added).queryByText('Bearer abc')).not.toBeInTheDocument();
    expect(within(added).queryByText('Đi thay cho dòng bạn gõ ở bảng trên')).toBeNull();
  });

  it('header đã gõ mà mục Xác thực đặt đè thì nói rõ cái nào được gửi', async () => {
    hasTyped = true;
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'App tự thêm khi gửi' });
    expect(within(added).getByText('Đi thay cho dòng bạn gõ ở bảng trên')).toBeVisible();
    hasTyped = false;
  });

  it('dòng bị header gõ tay đè thì gạch đi, header khác ghi đè được thành một dòng', async () => {
    hasTyped = true;
    render(<HeadersSection id="list" />);
    await showAutomatic();
    const added = await screen.findByRole('region', { name: 'App tự thêm khi gửi' });
    expect(within(added).getByText('Dòng của bạn ở trên được dùng')).toBeVisible();
    await userEvent.click(within(added).getByRole('button', { name: 'Ghi đè Host' }));
    const doc = docOf('list')?.doc;
    expect(doc?.kind === 'request' && doc.headers).toMatchObject([
      { name: 'Host', value: 'a.test' },
    ]);
    hasTyped = false;
  });
});
