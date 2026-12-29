import { create } from 'zustand';
import { LINK_SCHEME, OLD_NAME } from '@/brand/name';
import { t } from '@/i18n';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { docOf, useDocs } from './docs';
import { hasUnsaved } from './drafts';
import { ownerOf } from './examples';
import { useSends } from './send';
import { openWorkspace, useSession } from './session';
import { openExample, openItem, whenTabsReady } from './tabs';
import { nodeOf } from './tree';
import { useKnown } from './workspaces';

/** Points straight at an item in the app on this machine. */
export interface Link {
  workspace: string;
  item: string;
  /** The example is in `item`. */
  example: string | null;
}

/** The item just opened by link, for the tree to reveal. */
export const useOpenedLink = create<{ link: Link | null }>(() => ({ link: null }));

const START = `${LINK_SCHEME}://open?`;
/** Browsers add a slash after `open`, and editors wrap links in `<…>`. */
/** Links copied before the app was renamed still open. */
export const SCHEMES = `(?:${LINK_SCHEME}|${OLD_NAME})`;
const LINK = new RegExp(`^<?${SCHEMES}://open/?\\?([^>]*)>?$`, 'i');

/** `null` when no workspace is open. */
export function linkTo(item: string, example?: string): string | null {
  const { workspace } = useSession.getState();
  if (!workspace) return null;
  const parts = { workspace: workspace.id, item, ...(example && { example }) };
  return START + new URLSearchParams(parts);
}

export function parseLink(text: string): Link | null {
  const query = LINK.exec(text.trim())?.[1];
  const parts = new URLSearchParams(query);
  const workspace = parts.get('workspace');
  const item = parts.get('item');
  return workspace && item ? { workspace, item, example: parts.get('example') } : null;
}

/** For the tree to reveal an example, used when it was just created elsewhere. */
export function showInTree(item: string, example: string): void {
  const { workspace } = useSession.getState();
  if (workspace) useOpenedLink.setState({ link: { workspace: workspace.id, item, example } });
}

const others: { prefix: RegExp; open: (text: string) => void }[] = [];

/** A feature accepts one more kind of `apivo://` link. */
export function addLinkHandler(prefix: RegExp, open: (text: string) => void): void {
  others.push({ prefix, open });
}

export async function openLink(text: string): Promise<boolean> {
  const other = others.find(({ prefix }) => prefix.test(text.trim()));
  if (other) {
    other.open(text);
    return true;
  }
  const link = parseLink(text);
  return link ? goTo(link) : refuse(t("This isn't a valid app link"));
}

/** Opens exactly the place the link points at, even in another workspace. `false` when it cannot. */
export async function goTo(link: Link): Promise<boolean> {
  if (useSession.getState().workspace?.id !== link.workspace && !(await enter(link))) return false;
  if (!nodeOf(link.item)) {
    return refuse(
      t("Can't find what this link points to"),
      t('It may have been deleted or moved.'),
    );
  }
  if (link.example && ownerOf(link.example)) openExample(link.example);
  else openItem(link.item);
  useOpenedLink.setState({ link });
  return true;
}

function refuse(title: string, description?: string): false {
  toast(title, { kind: 'error', description });
  return false;
}

async function enter({ workspace }: Link): Promise<boolean> {
  const target = useKnown.getState().list.find(({ id }) => id === workspace);
  if (!target) {
    return refuse(
      t('This workspace has never been opened on this machine'),
      t("Open that workspace's folder once, then use the link again."),
    );
  }
  const isBusy =
    Object.keys(useSends.getState().sending).length > 0 ||
    Object.keys(useDocs.getState().docs).some((id) => hasUnsaved(docOf(id)));
  const isAgreed =
    !isBusy ||
    (await confirm({
      title: t('Switch to workspace “{name}”?', { name: target.name }),
      message: t(
        'There are unsaved changes or running requests here. Unsaved text is kept and will be back when you reopen this workspace.',
      ),
      confirmLabel: t('Switch to it'),
    }));
  if (!isAgreed || !(await openWorkspace(target.path))) return false;
  await whenTabsReady();
  return true;
}
