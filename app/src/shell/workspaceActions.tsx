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

/** The new window starts from the recorded tabs, so what was just opened must be recorded first. */
export async function openApart(path: string): Promise<void> {
  await writeNow();
  await attempt(t("Couldn't open a new window"), async () => platform.openWindow?.(path));
}

export const setStar = ({ id }: Known, starred: boolean): Promise<boolean> =>
  attempt(t("Couldn't make the change"), () => call('workspace.star', { id, starred }));

export async function setArchived(known: Known, archived: boolean): Promise<void> {
  const { id, name } = known;
  const work = () => call('workspace.archive', { id, archived });
  if (!(await attempt(t("Couldn't make the change"), work)) || !archived) return;
  toast(t('Archived {name}', { name }), {
    description: t('Files were not touched. Find it again on the Workspaces page, under Archived.'),
    action: { label: t('Undo'), run: () => void setArchived(known, false) },
  });
}

export async function forget({ id, name, path }: Known): Promise<void> {
  const set = (forgotten: boolean) =>
    attempt(t("Couldn't make the change"), () => call('workspace.forget', { id, forgotten }));
  if (!(await set(true))) return;
  toast(t('Removed {name} from the list', { name }), {
    description: t('Files are still in {path}. Open that folder again to get everything back.', {
      path,
    }),
    action: { label: t('Undo'), run: () => void set(false) },
  });
}

export async function renameWorkspace({ id, name }: Known): Promise<void> {
  const next = await ask({
    title: t('Rename workspace'),
    label: t('Name'),
    initial: name,
    submitLabel: t('Rename'),
  });
  if (!next || next === name) return;
  await attempt(t("Couldn't rename it"), () => call('workspace.update', { id, name: next }));
}

/** The user tells the app where the folder now is. */
export async function locate({ id, name }: Known): Promise<void> {
  const path = await platform.pickFolder({ title: t('Which folder is {name} in?', { name }) });
  if (!path) return;
  const work = async () => {
    const found = await call('workspace.locate', { id, path });
    toast(t('Found {name}', { name }), { kind: 'ok', description: found });
  };
  await attempt(t("Couldn't locate it"), work);
}

/** Why this workspace cannot open yet, said briefly for lists. */
export function troubleOf({ presence }: KnownWorkspace): string | null {
  if (presence === 'missing') return t('Folder is missing');
  return presence === 'broken' ? t("Can't read the workspace file") : null;
}

/** Clicking a row in the list. A lost folder cannot be opened, only located. */
export const visit = (known: KnownWorkspace): Promise<unknown> =>
  known.presence === 'missing' ? locate(known) : openWorkspace(known.path);

export const startMoving = (known: Known): Promise<unknown> =>
  openDialog((close) => <MoveWorkspace known={known} close={close} />);

export const startRemoving = (known: Known): Promise<unknown> =>
  openDialog((close) => <RemoveWorkspace known={known} close={close} />);

/** Everything that can be done with a workspace, for the menu in every list. */
export function workspaceMenu(known: KnownWorkspace): MenuEntry[] {
  const { path, starred, archivedAt } = known;
  const isMissing = known.presence === 'missing';
  /** Rename, move and delete all need to read the workspace's files. */
  const isWhole = !troubleOf(known);
  return [
    { heading: known.name, detail: path },
    '-',
    !isMissing &&
      !isCurrent(known) && {
        label: t('Open'),
        icon: FolderOpen,
        onSelect: () => void openWorkspace(path),
      },
    isWhole &&
      platform.openWindow && {
        label: t('Open in new window'),
        icon: ExternalLink,
        onSelect: () => void openApart(path),
      },
    isMissing && {
      label: t('Locate folder…'),
      icon: FolderSearch,
      onSelect: () => void locate(known),
    },
    !isMissing && {
      label: t('Show in folder'),
      icon: FolderOpen,
      onSelect: () => void platform.reveal(path),
    },
    '-',
    {
      label: starred ? t('Unstar') : t('Star'),
      icon: starred ? StarOff : Star,
      onSelect: () => void setStar(known, !starred),
    },
    isWhole && {
      label: t('Rename…'),
      icon: Pencil,
      onSelect: () => void renameWorkspace(known),
    },
    isCurrent(known) && {
      label: t('Workspace settings'),
      icon: SlidersHorizontal,
      onSelect: () => runCommand('workspace.settings'),
    },
    isWhole && {
      label: t('Move to another folder…'),
      icon: FolderInput,
      onSelect: () => void startMoving(known),
    },
    ...workspaceExtras(isCurrent(known)),
    '-',
    {
      label: archivedAt ? t('Unarchive') : t('Archive'),
      icon: archivedAt ? ArchiveRestore : Archive,
      onSelect: () => void setArchived(known, !archivedAt),
    },
    !isCurrent(known) && {
      label: t('Remove from list'),
      icon: ListX,
      onSelect: () => void forget(known),
    },
    isWhole && {
      label: t('Delete…'),
      icon: Trash2,
      danger: true,
      onSelect: () => void startRemoving(known),
    },
  ];
}
