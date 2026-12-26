import { create } from 'zustand';
import type { AppInfo, RecentWorkspace, WorkspaceInfo } from '@/engine/api';
import { call, enterWorkspace, errorMessage, listen } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { checkDrafts, fillDrafts } from './docs';
import { dispatch, onEngine } from './events';
import { writeNow } from './later';
import { fillMemory, recall, remember } from './memory';
import { loadSettings } from './settings';
import { fillTree } from './tree';

const LAST = 'lastWorkspace';

export const useSession = create<{
  phase: 'starting' | 'welcome' | 'open' | 'failed';
  app: AppInfo | null;
  workspace: WorkspaceInfo | null;
  recent: RecentWorkspace[];
  /** Vì sao không mở được app hoặc workspace. */
  problem: string | null;
}>(() => ({ phase: 'starting', app: null, workspace: null, recent: [], problem: null }));

export async function start(): Promise<void> {
  try {
    // Chưa đọc được cài đặt mà đã hỏng thì câu báo vẫn phải đúng tiếng của người dùng.
    setLanguage('system');
    listen((envelope) => dispatch(envelope, useSession.getState().workspace?.id ?? null));
    const [app, states] = await Promise.all([call('app.info'), call('state.all'), loadSettings()]);
    fillMemory(states);
    useSession.setState({ app });
    const last = recall<string | null>(LAST, null, 'app');
    if (last && (await isWorkspace(last))) await openWorkspace(last);
    else await welcome();
  } catch (error) {
    useSession.setState({ phase: 'failed', problem: errorMessage(error) });
  }
}

export async function isWorkspace(path: string): Promise<boolean> {
  return (await call('workspace.inspect', { path })).isWorkspace;
}

async function welcome(problem: string | null = null): Promise<void> {
  const recent = await call('workspace.recent');
  useSession.setState({ phase: 'welcome', workspace: null, recent, problem });
}

export async function openWorkspace(path: string): Promise<void> {
  try {
    await enter(await call('workspace.open', { path }));
  } catch (error) {
    await welcome(errorMessage(error));
  }
}

export async function createWorkspace(path: string, name: string): Promise<void> {
  await enter(await call('workspace.create', { path, name }));
}

async function enter(workspace: WorkspaceInfo): Promise<void> {
  await writeNow();
  // Bỏ cây cũ xuống trước, để không khung nào vẽ dữ liệu của workspace này bằng tab của workspace kia.
  useSession.setState({ phase: 'starting', workspace: null });
  enterWorkspace(workspace.id);
  const [tree, states, drafts, recent] = await Promise.all([
    call('workspace.tree'),
    call('state.all'),
    call('draft.list'),
    call('workspace.recent'),
  ]);
  fillMemory(states);
  fillTree(tree);
  fillDrafts(drafts as Parameters<typeof fillDrafts>[0]);
  remember(LAST, workspace.path, 'app');
  useSession.setState({ phase: 'open', workspace, recent, problem: null });
  void checkDrafts();
}

export async function closeWorkspace(): Promise<void> {
  remember(LAST, null, 'app');
  await writeNow();
  await call('workspace.close');
  enterWorkspace(null);
  await welcome();
}

onEngine('resync', async () => {
  const { workspace } = useSession.getState();
  if (!workspace) return;
  // Phần ruột có thể vừa khởi động lại, lúc đó nó không còn giữ workspace nào.
  const open = await call('workspace.info').catch(() => null);
  if (!open) await openWorkspace(workspace.path);
});
