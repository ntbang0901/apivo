import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, type MockInstance, vi } from 'vitest';
import type { FolderInfo, WorkspaceInfo } from '@/engine/api';
import * as scratch from '@/state/scratch';
import * as session from '@/state/session';
import { useSession } from '@/state/session';
import { type FakeEngine, fakeEngine } from '../../tests/engine';
import { CreateWorkspace } from './CreateWorkspace';
import * as registry from './registry';

let create: MockInstance<typeof session.createWorkspace>;
let open: MockInstance<typeof session.openWorkspace>;
const close = vi.fn();
const field = (name: string) => screen.getByRole('textbox', { name });

let engine: FakeEngine;
let folder: Partial<FolderInfo>;

beforeEach(() => {
  create = vi.spyOn(session, 'createWorkspace').mockResolvedValue(true);
  open = vi.spyOn(session, 'openWorkspace').mockResolvedValue(true);
  close.mockClear();
  folder = {};
  engine = fakeEngine({
    'workspace.suggest': ({ name }) => `/nha/s1post/${name}`,
    'workspace.inspect': () =>
      ({ isWorkspace: false, hasFiles: false, inside: null, ...folder }) as FolderInfo,
  });
});

describe('hộp tạo workspace', () => {
  it('thư mục đi theo tên cho tới khi người dùng tự gõ', async () => {
    render(<CreateWorkspace initial="project" close={close} />);
    await userEvent.type(field('Name'), 'kho');
    await vi.waitFor(() => expect(field('Folder')).toHaveValue('/nha/s1post/kho'));
    await userEvent.clear(field('Folder'));
    await userEvent.type(field('Folder'), '/cho/khac');
    await userEvent.type(field('Name'), ' hang');
    expect(field('Folder')).toHaveValue('/cho/khac');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    expect(create).toHaveBeenCalledWith('/cho/khac', 'kho hang', 'project');
    await vi.waitFor(() => expect(close).toHaveBeenCalled());
  });

  it('gõ tên rồi Enter ngay thì thư mục vẫn đúng theo tên vừa gõ', async () => {
    let answer: (path: string) => void = () => {};
    engine = fakeEngine({
      'workspace.suggest': ({ name }) =>
        name === 'workspace' ? `/nha/s1post/${name}` : new Promise((done) => (answer = done)),
    });
    render(<CreateWorkspace initial="empty" close={close} />);
    await vi.waitFor(() => expect(field('Folder')).toHaveValue('/nha/s1post/workspace'));
    await userEvent.click(field('Name'));
    await userEvent.paste('kho');
    await userEvent.keyboard('{Enter}');
    expect(create).not.toHaveBeenCalled();
    answer('/nha/s1post/kho');
    await vi.waitFor(() =>
      expect(create).toHaveBeenCalledWith('/nha/s1post/kho', 'kho', undefined),
    );
  });

  it('chưa có tên thì chưa tạo được', () => {
    render(<CreateWorkspace initial="empty" close={close} />);
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
  });

  it('thư mục đã là workspace thì mở, không tạo đè lên', async () => {
    folder = { isWorkspace: true };
    render(<CreateWorkspace initial="empty" close={close} />);
    await userEvent.click(await screen.findByRole('button', { name: 'Open' }));
    expect(open).toHaveBeenCalledWith('/nha/s1post/workspace');
    expect(create).not.toHaveBeenCalled();
  });

  it('chuyển từ app khác: tạo xong thì mở luôn chỗ nhập', async () => {
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    render(<CreateWorkspace initial="import" close={close} />);
    await userEvent.type(field('Name'), 'kho');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    await vi.waitFor(() => expect(run).toHaveBeenCalledWith('import.migrate'));
    expect(create).toHaveBeenCalledWith('/nha/s1post/kho', 'kho', undefined);
    expect(close.mock.invocationCallOrder[0]).toBeLessThan(run.mock.invocationCallOrder[0] ?? 0);
  });

  it('đã chuyển khu nháp mà mở không xong thì đóng hộp, không bày đồ của khu nháp ra chỗ khác', async () => {
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    const restore = vi.spyOn(scratch, 'bringBack');
    run.mockClear();
    useSession.setState({ workspace: { id: 'nhap', scratch: true } as WorkspaceInfo });
    open.mockResolvedValue(false);
    const contents = { path: '/nhap', collections: 1, requests: 1, environments: 0, datasets: 0 };
    engine = fakeEngine({
      'workspace.suggest': ({ name }) => `/nha/s1post/${name}`,
      'workspace.scratchContents': () => ({
        ...contents,
        mocks: 0,
        headerPresets: 0,
        sends: 0,
        drafts: 0,
        something: true,
      }),
      'workspace.adopt': ({ path }) => ({ path }) as WorkspaceInfo,
    });
    render(<CreateWorkspace initial="import" close={close} />);
    await screen.findByRole('checkbox');
    await userEvent.type(field('Name'), 'kho');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    await vi.waitFor(() => expect(close).toHaveBeenCalled());
    expect(engine.paramsOf('workspace.adopt')).toHaveLength(1);
    expect(restore).not.toHaveBeenCalled();
    expect(run).not.toHaveBeenCalled();
    useSession.setState({ workspace: null });
  });

  it('tạo hỏng thì nói vì sao và giữ nguyên chữ đã gõ', async () => {
    create.mockRejectedValueOnce(new Error('Ổ đĩa đầy'));
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    render(<CreateWorkspace initial="import" close={close} />);
    await userEvent.type(field('Name'), 'kho');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    expect(await screen.findByText(/Ổ đĩa đầy/)).toBeInTheDocument();
    expect(field('Name')).toHaveValue('kho');
    expect(close).not.toHaveBeenCalled();
    expect(run).not.toHaveBeenCalled();
    await userEvent.type(field('Name'), ' 2');
    expect(screen.queryByText(/Ổ đĩa đầy/)).not.toBeInTheDocument();
  });

  it('lấy từ Git: thấy tiến độ, và bấm Dừng là dừng đúng lần đang chạy', async () => {
    engine = fakeEngine({
      'workspace.suggest': ({ name }) => `/nha/s1post/${name}`,
      'workspace.clone': () => new Promise(() => {}),
    });
    render(<CreateWorkspace initial="git" close={close} />);
    await userEvent.type(field('Git repository URL'), 'git@may-chu:nhom/kho.git');
    await vi.waitFor(() => expect(field('Folder')).toHaveValue('/nha/s1post/kho'));
    await userEvent.click(screen.getByRole('button', { name: 'Clone' }));
    const [asked] = engine.paramsOf('workspace.clone');
    const job = asked?.job ?? '';
    engine.emit({ type: 'cloneProgress', job, stage: 'receiving', percent: 40 });
    expect(await screen.findByText('Downloading về 40%')).toBeInTheDocument();
    engine.emit({ type: 'cloneProgress', job: 'lần khác', stage: 'receiving', percent: 90 });
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '40');
    await userEvent.click(screen.getByRole('button', { name: 'Stop' }));
    expect(engine.paramsOf('workspace.stopClone')).toEqual([{ job }]);
  });

  it('đang tạo ở ổ không trả lời mà bấm Hủy thì bỏ lượt tạo, không mở chỗ nhập', async () => {
    let made: (isMade: boolean) => void = () => {};
    create.mockReturnValue(new Promise((resolve) => (made = resolve)));
    const abandon = vi.spyOn(session, 'abandonOpening').mockImplementation(() => made(false));
    const run = vi.spyOn(registry, 'runCommand').mockReturnValue(undefined);
    render(<CreateWorkspace initial="import" close={close} />);
    await userEvent.type(field('Name'), 'kho');
    await userEvent.click(screen.getByRole('button', { name: 'Create' }));
    await vi.waitFor(() => expect(create).toHaveBeenCalled());
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(abandon).toHaveBeenCalled();
    expect(close).toHaveBeenCalled();
    await new Promise((done) => setTimeout(done));
    expect(run).not.toHaveBeenCalled();
  });
});
