import { render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PreviewHeader } from '@/engine/api';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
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
      warnings: [],
      error: null,
    }),
  });
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...shop } },
    { id: 'list', parent: 'shop', open: true, doc: { kind: 'request', ...blankRequest() } },
  ]);
});

describe('HeadersSection', () => {
  it('mỗi header chỉ hiện ở một nơi, và header đăng nhập bị che', async () => {
    render(<HeadersSection id="list" />);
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
    const added = await screen.findByRole('region', { name: 'App tự thêm khi gửi' });
    expect(within(added).getByText('Đi thay cho dòng bạn gõ ở bảng trên')).toBeVisible();
    hasTyped = false;
  });
});
