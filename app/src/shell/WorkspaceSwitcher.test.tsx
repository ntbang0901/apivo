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
  const list = [
    known('hien-tai', { name: 'Hiện tại' }),
    known('thanh-toan', { name: 'Thanh toán' }),
    known('kho', { name: 'Kho hàng', starred: true }),
    known('cu', { name: 'Cũ', archivedAt: 1 }),
    known('mat', { name: 'Đã mất', presence: 'missing' }),
  ];
  engine = fakeEngine({
    // Nhánh Git vừa đổi ở ngoài app, danh sách đang giữ thì chưa biết.
    'workspace.list': () => list.map((one) => ({ ...one, branch: 'nhanh-moi' })),
    'workspace.details': () => ({
      collections: 2,
      environments: 1,
      requests: 9,
      changes: null,
      size: 1,
    }),
  });
  fillKnown(list);
  useSwitcher.setState({ open: false });
  render(<WorkspaceSwitcher />);
  await userEvent.click(screen.getByRole('button', { name: /Switch workspace/ }));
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

  it('mỗi lần mở là hỏi lại nhánh Git', async () => {
    await vi.waitFor(() => expect(pointed()).toHaveTextContent('nhanh-moi'));
  });

  it('gõ không dấu cũng tìm được, tìm được cả theo thư mục', async () => {
    await userEvent.keyboard('thanh toan');
    expect(names()).toEqual([expect.stringContaining('Thanh toán')]);
    await userEvent.clear(screen.getByRole('combobox'));
    await userEvent.keyboard('du-an/kho');
    expect(pointed()).toHaveTextContent('Kho hàng');
    await userEvent.keyboard('zzz');
    expect(screen.getByText('No matching workspace')).toBeInTheDocument();
  });

  it('chỉ đọc bên trong workspace đang được trỏ tới', async () => {
    await vi.waitFor(() => expect(engine.paramsOf('workspace.details')).toEqual([{ id: 'kho' }]));
    await userEvent.keyboard('{ArrowDown}{ArrowDown}');
    expect(pointed()).toHaveTextContent('Thanh toán');
  });

  it('mũi tên phải sang khung xem trước, lên xuống giữa các nút, trái là về ô tìm', async () => {
    await userEvent.keyboard('{ArrowRight}');
    expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    expect(screen.getByRole('button', { name: 'Open in new window' })).toHaveFocus();
    await userEvent.keyboard('{ArrowLeft}');
    expect(screen.getByRole('combobox')).toHaveFocus();
  });

  it('thư mục đã mất thì không mở, chỉ hỏi nó đang ở đâu', async () => {
    const pick = vi.spyOn(platform, 'pickFolder').mockResolvedValue(null);
    await userEvent.keyboard('da mat{Meta>}{Enter}{/Meta}');
    expect(open).not.toHaveBeenCalled();
    expect(apart).not.toHaveBeenCalled();
    expect(pick).toHaveBeenCalledWith({ title: 'Which folder is Đã mất in?' });
  });
});
