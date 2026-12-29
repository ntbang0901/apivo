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
    // a Git branch just changed outside the app is unknown to the held list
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

describe('the workspace switcher', () => {
  it('starred come first, archived do not show', () => {
    expect(names()).toEqual([
      expect.stringContaining('Kho hàng'),
      expect.stringContaining('Hiện tại'),
      expect.stringContaining('Thanh toán'),
      expect.stringContaining('Đã mất'),
    ]);
  });

  it('opening then Enter goes to another, not reopening the current one', async () => {
    await userEvent.keyboard('{Enter}');
    expect(open).toHaveBeenCalledWith('/du-an/kho');
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
  });

  it('each opening asks the Git branch again', async () => {
    await vi.waitFor(() => expect(pointed()).toHaveTextContent('nhanh-moi'));
  });

  it('finds without typing accents, and by folder', async () => {
    await userEvent.keyboard('thanh toan');
    expect(names()).toEqual([expect.stringContaining('Thanh toán')]);
    await userEvent.clear(screen.getByRole('combobox'));
    await userEvent.keyboard('du-an/kho');
    expect(pointed()).toHaveTextContent('Kho hàng');
    await userEvent.keyboard('zzz');
    expect(screen.getByText('No matching workspace')).toBeInTheDocument();
  });

  it('only reads inside the workspace pointed at', async () => {
    await vi.waitFor(() => expect(engine.paramsOf('workspace.details')).toEqual([{ id: 'kho' }]));
    await userEvent.keyboard('{ArrowDown}{ArrowDown}');
    expect(pointed()).toHaveTextContent('Thanh toán');
  });

  it('right arrow moves to the preview, up and down between buttons, left back to the search box', async () => {
    await userEvent.keyboard('{ArrowRight}');
    expect(screen.getByRole('button', { name: 'Open' })).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    expect(screen.getByRole('button', { name: 'Open in new window' })).toHaveFocus();
    await userEvent.keyboard('{ArrowLeft}');
    expect(screen.getByRole('combobox')).toHaveFocus();
  });

  it('a missing folder does not open, only asks where it is', async () => {
    const pick = vi.spyOn(platform, 'pickFolder').mockResolvedValue(null);
    await userEvent.keyboard('da mat{Meta>}{Enter}{/Meta}');
    expect(open).not.toHaveBeenCalled();
    expect(apart).not.toHaveBeenCalled();
    expect(pick).toHaveBeenCalledWith({ title: 'Which folder is Đã mất in?' });
  });
});
