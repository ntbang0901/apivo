import {
  Archive,
  ArchiveRestore,
  ExternalLink,
  FolderInput,
  FolderOpen,
  FolderSearch,
  ListX,
  Pencil,
  SlidersHorizontal,
  Star,
  StarOff,
  Trash2,
} from 'lucide-react';
import type { KnownWorkspace } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { writeNow } from '@/state/later';
import { openWorkspace, useSession } from '@/state/session';
import { ask, openDialog } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { toast, toastError } from '@/ui/toast';
import { MoveWorkspace } from './MoveWorkspace';
import { RemoveWorkspace } from './RemoveWorkspace';
import { runCommand, workspaceExtras } from './registry';

type Known = Pick<KnownWorkspace, 'id' | 'name' | 'path'>;

async function attempt(problem: string, work: () => Promise<unknown>): Promise<boolean> {
  try {
    await work();
    return true;
  } catch (error) {
    toastError(problem, error);
    return false;
  }
}

export const isCurrent = ({ id }: Pick<Known, 'id'>): boolean =>
  useSession.getState().workspace?.id === id;

/** Cửa sổ mới bắt đầu từ những tab đã ghi, nên phải ghi xong cái vừa mở. */
export async function openApart(path: string): Promise<void> {
  await writeNow();
  await attempt(t('Chưa mở được cửa sổ mới'), async () => platform.openWindow?.(path));
}

export const setStar = ({ id }: Known, starred: boolean): Promise<boolean> =>
  attempt(t('Chưa đổi được'), () => call('workspace.star', { id, starred }));

export async function setArchived(known: Known, archived: boolean): Promise<void> {
  const { id, name } = known;
  const work = () => call('workspace.archive', { id, archived });
  if (!(await attempt(t('Chưa đổi được'), work)) || !archived) return;
  toast(t('Đã lưu trữ {name}', { name }), {
    description: t('File không bị đụng tới. Tìm lại nó ở trang Workspace, mục Đã lưu trữ.'),
    action: { label: t('Hoàn tác'), run: () => void setArchived(known, false) },
  });
}

export async function forget({ id, name, path }: Known): Promise<void> {
  const set = (forgotten: boolean) =>
    attempt(t('Chưa đổi được'), () => call('workspace.forget', { id, forgotten }));
  if (!(await set(true))) return;
  toast(t('Đã bỏ {name} khỏi danh sách', { name }), {
    description: t('File còn nguyên trong {path}. Mở lại thư mục đó là thấy như cũ.', { path }),
    action: { label: t('Hoàn tác'), run: () => void set(false) },
  });
}

export async function renameWorkspace({ id, name }: Known): Promise<void> {
  const next = await ask({
    title: t('Đổi tên workspace'),
    label: t('Tên'),
    initial: name,
    submitLabel: t('Đổi tên'),
  });
  if (!next || next === name) return;
  await attempt(t('Chưa đổi được tên'), () => call('workspace.update', { id, name: next }));
}

/** Người dùng chỉ cho app thư mục đang ở đâu. */
export async function locate({ id, name }: Known): Promise<void> {
  const path = await platform.pickFolder({ title: t('{name} đang ở thư mục nào?', { name }) });
  if (!path) return;
  const work = async () => {
    const found = await call('workspace.locate', { id, path });
    toast(t('Đã thấy lại {name}', { name }), { kind: 'ok', description: found });
  };
  await attempt(t('Chưa thấy lại được'), work);
}

/** Vì sao workspace này chưa mở được, nói ngắn để hiện trong các danh sách. */
export function troubleOf({ presence }: KnownWorkspace): string | null {
  if (presence === 'missing') return t('Không thấy thư mục');
  return presence === 'broken' ? t('Không đọc được {manifest}') : null;
}

/** Bấm vào một dòng trong danh sách. Thư mục đã mất thì mở không được, chỉ có thể tìm lại. */
export const visit = (known: KnownWorkspace): Promise<unknown> =>
  known.presence === 'missing' ? locate(known) : openWorkspace(known.path);

export const startMoving = (known: Known): Promise<unknown> =>
  openDialog((close) => <MoveWorkspace known={known} close={close} />);

export const startRemoving = (known: Known): Promise<unknown> =>
  openDialog((close) => <RemoveWorkspace known={known} close={close} />);

/** Mọi việc làm được với một workspace, dùng cho menu ở mọi danh sách. */
export function workspaceMenu(known: KnownWorkspace): MenuEntry[] {
  const { path, starred, archivedAt } = known;
  const isMissing = known.presence === 'missing';
  /** Đổi tên, chuyển và xóa đều phải đọc được file của workspace. */
  const isWhole = !troubleOf(known);
  return [
    { heading: known.name, detail: path },
    '-',
    !isMissing &&
      !isCurrent(known) && {
        label: t('Mở'),
        icon: FolderOpen,
        onSelect: () => void openWorkspace(path),
      },
    isWhole &&
      platform.openWindow && {
        label: t('Mở ở cửa sổ mới'),
        icon: ExternalLink,
        onSelect: () => void openApart(path),
      },
    isMissing && {
      label: t('Tìm lại thư mục…'),
      icon: FolderSearch,
      onSelect: () => void locate(known),
    },
    !isMissing && {
      label: t('Xem trong thư mục'),
      icon: FolderOpen,
      onSelect: () => void platform.reveal(path),
    },
    '-',
    {
      label: starred ? t('Bỏ sao') : t('Gắn sao'),
      icon: starred ? StarOff : Star,
      onSelect: () => void setStar(known, !starred),
    },
    isWhole && {
      label: t('Đổi tên…'),
      icon: Pencil,
      onSelect: () => void renameWorkspace(known),
    },
    isCurrent(known) && {
      label: t('Cài đặt workspace này'),
      icon: SlidersHorizontal,
      onSelect: () => runCommand('workspace.settings'),
    },
    isWhole && {
      label: t('Chuyển sang thư mục khác…'),
      icon: FolderInput,
      onSelect: () => void startMoving(known),
    },
    ...workspaceExtras(isCurrent(known)),
    '-',
    {
      label: archivedAt ? t('Bỏ lưu trữ') : t('Lưu trữ'),
      icon: archivedAt ? ArchiveRestore : Archive,
      onSelect: () => void setArchived(known, !archivedAt),
    },
    !isCurrent(known) && {
      label: t('Bỏ khỏi danh sách'),
      icon: ListX,
      onSelect: () => void forget(known),
    },
    isWhole && {
      label: t('Xóa…'),
      icon: Trash2,
      danger: true,
      onSelect: () => void startRemoving(known),
    },
  ];
}
