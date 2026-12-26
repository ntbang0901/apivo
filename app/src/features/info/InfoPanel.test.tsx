import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Doc, ItemFacts, ParentLevel, TreeNode } from '@/engine/api';
import { platform } from '@/platform';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { useTree } from '@/state/tree';
import { fakeEngine } from '../../../tests/engine';
import { socket } from '../../../tests/kinds';
import { InfoPanel } from './InfoPanel';

const FACTS: ItemFacts = {
  path: '/nha/kho/API/Sach.yaml',
  inside: 'API/Sach.yaml',
  size: 2048,
  created: Date.UTC(2026, 4, 2),
  modified: Date.UTC(2026, 4, 3),
  git: { state: 'new' },
};
const commit = {
  id: '0123456789abcdef',
  at: Date.UTC(2025, 0, 5),
  author: 'An',
  title: 'Thêm sách',
};

const node = (id: string, name: string, parent: string | null, kind: TreeNode['kind']) =>
  ({ id, name, parent, kind, children: [], method: 'GET', url: '' }) as unknown as TreeNode;

const level = (some: Partial<ParentLevel>): ParentLevel => ({
  id: 'api',
  kind: 'collection',
  name: 'API',
  headers: [],
  auth: null,
  scripts: { beforeRequest: '', afterResponse: '' },
  checks: [],
  settings: blankSettings(),
  ...some,
});

function open(
  facts: ItemFacts,
  levels: ParentLevel[] = [],
  request = {},
  doc: Doc = { kind: 'request', ...blankRequest({ name: 'Sách', ...request }) },
) {
  const engine = fakeEngine({ 'item.facts': () => facts, 'item.lineage': () => levels });
  useTree.setState({
    collections: ['api'],
    environments: [],
    nodes: {
      api: node('api', 'API', null, 'collection'),
      sach: node('sach', 'Sách', 'api', doc.kind),
    },
  });
  useDocs.setState({
    docs: {
      sach: {
        id: 'sach',
        doc,
        saved: { doc, revision: '1' },
        parent: null,
        dirty: false,
        outside: null,
      },
      api: {
        id: 'api',
        doc: { kind: 'collection', ...blankCollection('API') },
        saved: null,
        parent: null,
        dirty: false,
        outside: null,
      },
    },
    problems: {},
  });
  render(<InfoPanel tab={{ type: 'item', id: 'sach' }} />);
  return engine;
}

describe('khung thông tin', () => {
  beforeEach(() => vi.restoreAllMocks());

  it('nói file ở đâu, nặng bao nhiêu, và chép được đường dẫn đầy đủ', async () => {
    const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
    open(FACTS);
    expect(await screen.findByText('API/Sach.yaml')).toBeVisible();
    expect(screen.getByText('2 KB')).toBeVisible();
    expect(screen.getByText('File này chưa được commit lần nào.')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Chép đường dẫn' }));
    expect(copy).toHaveBeenCalledWith('/nha/kho/API/Sach.yaml');
    await userEvent.click(screen.getByRole('button', { name: 'Chép ID' }));
    expect(copy).toHaveBeenLastCalledWith('sach');
  });

  it('có Git thì ngày tạo là ngày commit đầu, không phải ngày chép file về máy', async () => {
    open({
      ...FACTS,
      git: {
        state: 'tracked',
        created: commit,
        changed: { ...commit, author: 'Bình' },
        commits: 3,
      },
    });
    const file = await screen.findByRole('region', { name: 'File' });
    expect(within(file).getByText(/2025/)).toBeVisible();
    expect(screen.getByText(/Bình/)).toBeVisible();
  });

  it('không nói chưa commit khi không biết, và không nhắc Git khi chẳng có repo nào', async () => {
    open({ ...FACTS, git: { state: 'unknown' } });
    expect(await screen.findByText(/^Chưa hỏi được Git/)).toBeVisible();
    expect(screen.queryByText('File này chưa được commit lần nào.')).toBeNull();
    cleanup();
    open({ ...FACTS, git: { state: 'outside' } });
    expect(await screen.findByText('API/Sach.yaml')).toBeVisible();
    expect(screen.queryByRole('region', { name: 'Git' })).toBeNull();
  });

  it('kể đúng thứ nhận từ cấp trên, bỏ những gì request tự đặt', async () => {
    const levels = [
      level({
        auth: { type: 'bearer', token: 'x' },
        headers: [
          blankField({ name: 'X-Client', value: 'a' }),
          blankField({ name: 'Accept', value: 'b' }),
        ],
        scripts: { beforeRequest: 'pm', afterResponse: '' },
        settings: { ...blankSettings(), timeoutMs: 500 },
      }),
    ];
    open(FACTS, levels, { headers: [blankField({ name: 'accept', value: 'của tôi' })] });
    const section = await screen.findByRole('region', { name: 'Nhận từ cấp trên' });
    expect(within(section).getByText('Bearer Token')).toBeVisible();
    expect(within(section).getByText('X-Client')).toBeVisible();
    expect(within(section).queryByText('Accept')).toBeNull();
    expect(within(section).getByText('trước khi gửi')).toBeVisible();
    expect(within(section).getByText('Chờ tối đa')).toBeVisible();
  });

  it('WebSocket cũng nhận header, xác thực và script chạy trước, không có script sau response', async () => {
    const above = level({
      auth: { type: 'bearer', token: 'x' },
      headers: [blankField({ name: 'X-Client', value: 'a' })],
      scripts: { beforeRequest: 'pm', afterResponse: 'pm' },
    });
    open(FACTS, [above], {}, socket({ name: 'Giá' }));
    const section = await screen.findByRole('region', { name: 'Nhận từ cấp trên' });
    expect(within(section).getByText('Bearer Token')).toBeVisible();
    expect(within(section).getByText('X-Client')).toBeVisible();
    expect(within(section).getByText('trước khi gửi')).toBeVisible();
  });
});
