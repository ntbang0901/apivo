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
  /** Thư mục của workspace đang mở không còn ở chỗ cũ. */
  lost: boolean;
  /** Thư mục đang được mở. Workspace lớn hay ổ mạng thì mất vài giây. */
  opening: string | null;
  /** Vì sao không mở được app hoặc workspace. */
  problem: string | null;
}>(() => ({
  phase: 'starting',
  app: null,
  workspace: null,
  lost: false,
  opening: null,
  problem: null,
}));

/** Khu nháp mang tên theo ngôn ngữ đang chọn, không theo chữ ghi trong file. */
export const workspaceTitle = (workspace: WorkspaceInfo | null): string =>
  workspace?.scratch ? t('Scratch space') : (workspace?.name ?? '');

let listening = false;
/** Tin của workspace đang được nạp. Bỏ đi thì file vừa đổi lúc đó không hiện ra cho tới lần đổi sau. */
let early: Envelope[] = [];

function hear(envelope: Envelope): void {
  const open = useSession.getState().workspace?.id ?? null;
  if (!open && envelope.workspace && envelope.workspace === currentWorkspace()) {
    early.push(envelope);
  } else dispatch(envelope, open);
}

/** `asked` là thư mục mà cửa sổ này được mở ra để làm việc cùng. */
export async function start(asked: string | null = null): Promise<void> {
  try {
    // Chưa đọc được cài đặt mà đã hỏng thì câu báo vẫn phải đúng tiếng của người dùng.
    setLanguage('system');
    if (!listening) {
      listen(hear);
      window.addEventListener('focus', lookAround);
      listening = true;
    }
    const [app, states] = await Promise.all([call('app.info'), call('state.all'), loadSettings()]);
    fillMemory(states);
    useSession.setState({ app });
    // Tải lại một cửa sổ thì vẫn ở workspace của nó, dù cửa sổ khác vừa mở cái khác.
    const last = asked ?? readOwn(LAST) ?? recall<string | null>(LAST, null, 'app');
    if (last) await openWorkspace(last);
    else await welcome();
  } catch (error) {
    useSession.setState({ phase: 'failed', problem: errorMessage(error) });
  }
}

/**
 * Bấm liền hai workspace thì cái sau đợi cái trước mở xong, nếu không cửa sổ có thể hiện cây của cái
 * này cùng bản nháp của cái kia.
 */
function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const mine = turn.then(work);
  turn = mine.catch(() => {});
  return mine;
}
let turn: Promise<unknown> = Promise.resolve();

async function welcome(problem: string | null = null): Promise<void> {
  // Không hỏi được danh sách thì vẫn phải có màn hình để làm việc khác.
  await loadKnown().catch(() => {});
  useSession.setState({ phase: 'welcome', workspace: null, lost: false, problem });
}

/** Mở một thư mục. Hỏng thì ở lại chỗ đang làm và cho biết vì sao. */
export const openWorkspace = (path: string): Promise<boolean> =>
  inTurn(async () => {
    const { workspace, lost } = useSession.getState();
    if (workspace?.path === path && !lost) return true;
    return switchTo(path, () => call('workspace.open', { path }));
  });

/** Chỗ thử ngay không cần chọn thư mục, được tạo ở lần đầu cần tới. */
export const openScratch = (): Promise<boolean> =>
  inTurn(async () => {
    if (useSession.getState().workspace?.scratch) return true;
    return switchTo(t('Scratch space'), () => call('workspace.scratch'));
  });

/** Bỏ lượt mở đang chờ. `null` khi không có lượt nào. */
let giveUp: (() => void) | null = null;

/**
 * Thư mục ở ổ mạng hay ổ đang ngủ có thể không bao giờ trả lời, nên lượt mở bỏ được giữa chừng.
 * Đang chờ ở màn khởi động thì về màn chào, nơi chọn được workspace khác.
 */
export function abandonOpening(): void {
  giveUp?.();
  const { opening, phase } = useSession.getState();
  useSession.setState({ opening: null });
  if (phase !== 'starting') return;
  // Không quên thì lần mở app sau lại chờ đúng thư mục vừa bỏ. Nó vẫn nằm trong danh sách gần đây.
  if (opening !== null) {
    // Hai cửa sổ có thể nhớ hai thư mục khác nhau, nên xét riêng từng chỗ nhớ.
    if (recall<string | null>(LAST, null, 'app') === opening) remember(LAST, null, 'app');
    if (readOwn(LAST) === opening) writeOwn(LAST, null);
  }
  enterWorkspace(null);
  void welcome();
}

type Abandoned = () => boolean;

/**
 * Chạy một lượt mà `abandonOpening` bỏ ngang được: lượt đó trả `false` ngay và nhường hàng đợi, còn
 * `work` hỏi `isAbandoned` sau mỗi lần chờ để không kéo người dùng theo.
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

/** Phần ruột vẫn giữ workspace mở muộn cho tới khi được trả lại. */
const release = (id: string): void => void callIn(id, 'workspace.close').catch(() => {});

/** `false` khi người dùng bỏ giữa chừng. Lỗi thì ném ra để hộp tạo nói tại chỗ. */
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
  // Bỏ cây cũ xuống trước, để không khung nào vẽ dữ liệu của workspace này bằng tab của workspace kia.
  const left = useSession.getState().workspace;
  useSession.setState({ phase: 'starting', workspace: null, lost: false });
  if (left) {
    await sayGoodbye();
    await call('workspace.close').catch(() => {});
  }
  // Lúc này người dùng có thể đã ở màn chào, không được kéo họ sang workspace vừa bỏ.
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

/** Hỏi lại phần ruột về workspace đang mở. Thư mục bị dời đi thì phần ruột báo bằng một tin riêng. */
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

/** Đổi cài đặt của workspace đang mở và hiện ngay, không đợi tin báo từ phần ruột. */
export async function changeWorkspace(change: UpdateWorkspace): Promise<WorkspaceInfo> {
  const workspace = await call('workspace.update', change);
  show(workspace);
  return workspace;
}

/** `shared` là ghi vào `s1post.yaml`, không thì chỉ máy này thấy màu đó. */
export async function paintWorkspace(look: Look | null, shared: boolean): Promise<void> {
  show(await call('workspace.setLook', { look, shared }));
}

/** Người dùng hay dời thư mục ở Finder, hoặc đổi nhánh Git, rồi quay lại app. */
function lookAround(): void {
  if (useSession.getState().phase === 'open') refresh().catch(() => {});
  loadKnown().catch(() => {});
}

onEngine('workspaceChanged', () => void refresh().catch(() => {}));
onEngine('workspaceLost', () => useSession.setState({ lost: true }));
onEngine('workspaceMoved', ({ path }) => {
  const { id } = useSession.getState().workspace ?? {};
  void inTurn(async () => {
    // Trong lúc đợi tới lượt, người dùng có thể đã sang workspace khác, hoặc đã mở chỗ mới rồi.
    const now = useSession.getState().workspace;
    if (now?.id !== id || now?.path === path) return;
    await switchTo(path, () => call('workspace.open', { path }));
  });
});
onEngine('workspaceRemoved', () => {
  const { id, name = '' } = useSession.getState().workspace ?? {};
  void inTurn(async () => {
    if (useSession.getState().workspace?.id !== id) return;
    // Workspace đã mất nên những gì còn chờ ghi không còn chỗ để ghi nữa.
    await writeNow();
    await leave();
    toast(t('Deleted the workspace {name}', { name }));
  });
});
onEngine('resync', async () => {
  const { workspace } = useSession.getState();
  if (!workspace) return;
  // Phần ruột có thể vừa khởi động lại, lúc đó nó không còn giữ workspace nào.
  const open = await call('workspace.info').catch(() => null);
  if (!open) {
    useSession.setState({ workspace: null });
    await openWorkspace(workspace.path);
  }
});
