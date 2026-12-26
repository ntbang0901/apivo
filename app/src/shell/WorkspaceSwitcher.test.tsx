import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, type MockInstance, vi } from 'vitest';
import { platform } from '@/platform';
import * as session from '@/state/session';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { fillKnown, known } from '../../tests/workspaces';
import { useSwitcher, WorkspaceSwitcher } from './WorkspaceSwitcher';
import * as actions from './workspaceActions';

let engine: FakeEngine;
let open: MockInstance<typeof session.openWorkspace>;
let apart: MockInstance<typeof actions.openApart>;
const names = () => screen.getAllByRole('option').map((row) => row.textContent);
const pointed = () => screen.getByRole('option', { selected: true });

beforeEach(async () => {
  open = vi.spyOn(session, 'openWorkspace').mockResolvedValue(undefined as never);
  apart = vi.spyOn(actions, 'openApart').mockResolvedValue();
  engine = fakeEngine({
    'workspace.details': () => ({
      collections: 2,
      environments: 1,
      requests: 9,
      changes: null,
      size: 1,
    }),
  });
  fillKnown([
    known('hien-tai', { name: 'Hiện tại' }),
    known('thanh-toan', { name: 'Thanh toán' }),
    known('kho', { name: 'Kho hàng', starred: true }),
    known('cu', { name: 'Cũ', archivedAt: 1 }),
    known('mat', { name: 'Đã mất', presence: 'missing' }),
  ]);
  useSwitcher.setState({ open: false });
  render(<WorkspaceSwitcher />);
  await userEvent.click(screen.getByRole('button', { name: /Đổi workspace/ }));
  await vi.waitFor(() => expect(screen.getByRole('combobox')).toHaveFocus());
});

describe('hộp đổi workspace', () => {
  it('có sao đứng trước, cái đã lưu trữ không hiện', () => {
    expect(names()).toEqual([
      expect.stringContaining('Kho hàng'),
      expect.stringContaining('Hiện tại'),
      expect.stringContaining('Thanh toán'),
      expect.stringContaining('Đã mất'),
    ]);
  });

  it('mở ra rồi Enter là sang cái khác, không mở lại cái đang mở', async () => {
    await userEvent.keyboard('{Enter}');
    expect(open).toHaveBeenCalledWith('/du-an/kho');
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
  });

  it('gõ không dấu cũng tìm được, tìm được cả theo thư mục', async () => {
    await userEvent.keyboard('thanh toan');
    expect(names()).toEqual([expect.stringContaining('Thanh toán')]);
    await userEvent.clear(screen.getByRole('combobox'));
    await userEvent.keyboard('du-an/kho');
    expect(pointed()).toHaveTextContent('Kho hàng');
    await userEvent.keyboard('zzz');
    expect(screen.getByText('Không có workspace nào khớp')).toBeInTheDocument();
  });

  it('chỉ đọc bên trong workspace đang được trỏ tới', async () => {
    await vi.waitFor(() => expect(engine.paramsOf('workspace.details')).toEqual([{ id: 'kho' }]));
    await userEvent.keyboard('{ArrowDown}{ArrowDown}');
    expect(pointed()).toHaveTextContent('Thanh toán');
  });

  it('thư mục đã mất thì không mở, chỉ hỏi nó đang ở đâu', async () => {
    const pick = vi.spyOn(platform, 'pickFolder').mockResolvedValue(null);
    await userEvent.keyboard('da mat{Meta>}{Enter}{/Meta}');
    expect(open).not.toHaveBeenCalled();
    expect(apart).not.toHaveBeenCalled();
    expect(pick).toHaveBeenCalledWith({ title: 'Đã mất đang ở thư mục nào?' });
  });
});
