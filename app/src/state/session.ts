import { create } from 'zustand';
import type {
  AppInfo,
  Envelope,
  Look,
  Template,
  UpdateWorkspace,
  WorkspaceInfo,
} from '@/engine/api';
import {
  call,
  callIn,
  currentWorkspace,
  enterWorkspace,
  errorMessage,
  listen,
} from '@/engine/client';
import { setLanguage, t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';
import { checkDrafts, fillDrafts } from './docs';
import { dispatch, onEngine } from './events';
import { sayGoodbye } from './farewell';
import { writeNow } from './later';
import { fillMemory, recall, remember } from './memory';
import { readOwn, writeOwn } from './own';
import { loadSettings } from './settings';
import { fillTree } from './tree';
import { chooseEnvironment, hasChosenEnvironment } from './variables';
import { loadKnown } from './workspaces';

const LAST = 'lastWorkspace';

export const useSession = create<{
  phase: 'starting' | 'welcome' | 'open' | 'failed';
  app: AppInfo | null;
  workspace: WorkspaceInfo | null;
  /** The open workspace's folder is no longer where it was. */
  lost: boolean;
  /** The folder being opened. A large workspace or network drive takes seconds. */
  opening: string | null;
  /** Why the app or workspace could not open. */
  problem: string | null;
}>(() => ({
  phase: 'starting',
  app: null,
  workspace: null,
  lost: false,
  opening: null,
  problem: null,
}));

/** The scratch area is named in the current language, not by the text in the file. */
export const workspaceTitle = (workspace: WorkspaceInfo | null): string =>
  workspace?.scratch ? t('Scratch space') : (workspace?.name ?? '');

let listening = false;
/**
 * News of the workspace being loaded. Dropping it would hide a file changed right then until the next change.
 */
let early: Envelope[] = [];

function hear(envelope: Envelope): void {
  const open = useSession.getState().workspace?.id ?? null;
  if (!open && envelope.workspace && envelope.workspace === currentWorkspace()) {
    early.push(envelope);
  } else dispatch(envelope, open);
}

/** `asked` is the folder this window was opened to work with. */
export async function start(asked: string | null = null): Promise<void> {
  try {
    // Failing before settings are read, the message must still be in the user's language.
    setLanguage('system');
    if (!listening) {
      listen(hear);
      window.addEventListener('focus', lookAround);
      listening = true;
    }
    const [app, states] = await Promise.all([call('app.info'), call('state.all'), loadSettings()]);
    fillMemory(states);
    useSession.setState({ app });
    // Reloading a window stays on its workspace even if another window opened something else.
    const last = asked ?? readOwn(LAST) ?? recall<string | null>(LAST, null, 'app');
    if (last) await openWorkspace(last);
    else await welcome();
  } catch (error) {
    useSession.setState({ phase: 'failed', problem: errorMessage(error) });
  }
}

/**
 * Two workspaces pressed in a row: the later waits for the earlier, or the window could show one's tree with
 * the other's drafts.
 */
function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const mine = turn.then(work);
  turn = mine.catch(() => {});
  return mine;
}
let turn: Promise<unknown> = Promise.resolve();

async function welcome(problem: string | null = null): Promise<void> {
  // If the list cannot be asked there must still be a screen to do something else.
  await loadKnown().catch(() => {});
  useSession.setState({ phase: 'welcome', workspace: null, lost: false, problem });
}

/** Opens a folder. On failure stays where it was and says why. */
export const openWorkspace = (path: string): Promise<boolean> =>
  inTurn(async () => {
    const { workspace, lost } = useSession.getState();
    if (workspace?.path === path && !lost) return true;
    return switchTo(path, () => call('workspace.open', { path }));
  });

/** The try-it place needing no folder, created when first needed. */
export const openScratch = (): Promise<boolean> =>
  inTurn(async () => {
    if (useSession.getState().workspace?.scratch) return true;
    return switchTo(t('Scratch space'), () => call('workspace.scratch'));
  });

/** Abandons the pending open. `null` when there is none. */
let giveUp: (() => void) | null = null;

/**
 * A folder on a network or sleeping drive may never answer, so opening can be abandoned midway. Waiting on
 * the boot screen returns to the welcome screen, where another workspace can be chosen.
 */
export function abandonOpening(): void {
  giveUp?.();
  const { opening, phase } = useSession.getState();
  useSession.setState({ opening: null });
  if (phase !== 'starting') return;
  // Without forgetting it the next launch waits on the folder just abandoned. It is still in the recent list.
  if (opening !== null) {
    // Two windows can remember two folders, so each memory is checked on its own.
    if (recall<string | null>(LAST, null, 'app') === opening) remember(LAST, null, 'app');
    if (readOwn(LAST) === opening) writeOwn(LAST, null);
  }
  enterWorkspace(null);
  void welcome();
}

type Abandoned = () => boolean;

/**
 * Runs a round `abandonOpening` can interrupt: it returns `false` at once and yields the queue, while `work`
 * asks `isAbandoned` after each await so as not to drag the user along.
 */
async function abandonable(work: (isAbandoned: Abandoned) => Promise<boolean>): Promise<boolean> {
  let isAbandoned = false;
  const abandoned = new Promise<boolean>((resolve) => {
    giveUp = () => {
      isAbandoned = true;
      resolve(false);
    };
  });
  try {
    return await Promise.race([work(() => isAbandoned), abandoned]);
  } finally {
    giveUp = null;
  }
}

async function switchTo(shown: string, load: () => Promise<WorkspaceInfo>): Promise<boolean> {
  useSession.setState({ opening: shown });
  try {
    return await abandonable(async (isAbandoned) => {
      try {
        const workspace = await load();
        if (isAbandoned()) release(workspace.id);
        else await enter(workspace, isAbandoned);
        return !isAbandoned();
      } catch (error) {
        if (isAbandoned()) return false;
        if (useSession.getState().phase === 'open')
          toastError(t("Couldn't open the workspace"), error);
        else await welcome(errorMessage(error));
        return false;
      }
    });
  } finally {
    useSession.setState({ opening: null });
  }
}

/** The engine holds a late-opened workspace until it is given back. */
const release = (id: string): void => void callIn(id, 'workspace.close').catch(() => {});

/** `false` when the user gave up midway. Errors are thrown so the create dialog says so in place. */
export const createWorkspace = (
  path: string,
  name: string,
  template?: Template,
): Promise<boolean> =>
  inTurn(() =>
    abandonable(async (isAbandoned) => {
      const params = template ? { path, name, template } : { path, name };
      const workspace = await call('workspace.create', params);
      if (isAbandoned()) release(workspace.id);
      else await enter(workspace, isAbandoned);
      return !isAbandoned();
    }),
  );

async function enter(workspace: WorkspaceInfo, isAbandoned?: Abandoned): Promise<void> {
  try {
    await fill(workspace, isAbandoned);
  } catch (error) {
    if (isAbandoned?.()) return;
    await welcome(errorMessage(error));
    throw error;
  }
}

async function fill(workspace: WorkspaceInfo, isAbandoned?: Abandoned): Promise<void> {
  await writeNow();
  if (isAbandoned?.()) return release(workspace.id);
  // Drop the old tree first, so no pane draws this workspace's data with the other's tabs.
  const left = useSession.getState().workspace;
  useSession.setState({ phase: 'starting', workspace: null, lost: false });
  if (left) {
    await sayGoodbye();
    await call('workspace.close').catch(() => {});
  }
  // The user may be on the welcome screen by now; do not drag them to the abandoned workspace.
  if (isAbandoned?.()) return release(workspace.id);
  enterWorkspace(workspace.id);
  early = [];
  const [tree, states, drafts] = await Promise.all([
    call('workspace.tree'),
    call('state.all'),
    call('draft.list'),
    loadKnown(),
  ]);
  if (isAbandoned?.()) return release(workspace.id);
  fillMemory(states, workspace.id);
  fillTree(tree);
  fillDrafts(drafts as Parameters<typeof fillDrafts>[0]);
  if (workspace.environment && !hasChosenEnvironment()) chooseEnvironment(workspace.environment);
  remember(LAST, workspace.path, 'app');
  writeOwn(LAST, workspace.path);
  useSession.setState({ phase: 'open', workspace, problem: null });
  for (const envelope of early.splice(0)) hear(envelope);
  void checkDrafts();
}

export const closeWorkspace = (): Promise<void> =>
  inTurn(async () => {
    await writeNow();
    await sayGoodbye();
    await call('workspace.close');
    await leave();
  });

async function leave(problem: string | null = null): Promise<void> {
  remember(LAST, null, 'app');
  writeOwn(LAST, null);
  enterWorkspace(null);
  await welcome(problem);
}

/** Asks the engine about the open workspace again. A moved folder is reported by a separate event. */
async function refresh(): Promise<void> {
  const before = useSession.getState().workspace;
  if (!before) return;
  const workspace = await call('workspace.info');
  show(workspace);
}

function show(workspace: WorkspaceInfo): void {
  if (useSession.getState().workspace?.id === workspace.id) {
    useSession.setState({ workspace, lost: false });
  }
}

/** Changes the open workspace's settings and shows it at once, without waiting for the engine's news. */
export async function changeWorkspace(change: UpdateWorkspace): Promise<WorkspaceInfo> {
  const workspace = await call('workspace.update', change);
  show(workspace);
  return workspace;
}

/** Gives a workspace made under the earlier name of the app the current file names. */
export async function renameManifest(id: string): Promise<void> {
  show(await call('workspace.renameManifest', { id }));
}

/** `shared` writes to the workspace file, otherwise only this machine sees the color. */
export async function paintWorkspace(look: Look | null, shared: boolean): Promise<void> {
  show(await call('workspace.setLook', { look, shared }));
}

/** Users often move folders in Finder, or switch Git branches, then come back to the app. */
function lookAround(): void {
  if (useSession.getState().phase === 'open') refresh().catch(() => {});
  loadKnown().catch(() => {});
}

onEngine('workspaceChanged', () => void refresh().catch(() => {}));
onEngine('workspaceLost', () => useSession.setState({ lost: true }));
onEngine('workspaceMoved', ({ path }) => {
  const { id } = useSession.getState().workspace ?? {};
  void inTurn(async () => {
    // While waiting its turn the user may have moved to another workspace, or already opened the new place.
    const now = useSession.getState().workspace;
    if (now?.id !== id || now?.path === path) return;
    await switchTo(path, () => call('workspace.open', { path }));
  });
});
onEngine('workspaceRemoved', () => {
  const { id, name = '' } = useSession.getState().workspace ?? {};
  void inTurn(async () => {
    if (useSession.getState().workspace?.id !== id) return;
    // The workspace is gone, so what waits to be written has nowhere to go.
    await writeNow();
    await leave();
    toast(t('Deleted the workspace {name}', { name }));
  });
});
onEngine('resync', async () => {
  const { workspace } = useSession.getState();
  if (!workspace) return;
  // The engine may have just restarted, and then it holds no workspace.
  const open = await call('workspace.info').catch(() => null);
  if (!open) {
    useSession.setState({ workspace: null });
    await openWorkspace(workspace.path);
  }
});
