import { Link } from 'lucide-react';
import { workspaceName } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import type { TypedRow } from '@/shell/registry';
import { startCreating } from '@/shell/workspaces';
import { linkTo, openLink, parseLink, useOpenedLink } from '@/state/links';
import { useSession } from '@/state/session';
import { isGroup, isItem, nameOf, nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { revealItem } from './view';

/** Copies a link that opens an item directly, or an example inside it. */
export async function copyLink(item: string, example?: string): Promise<void> {
  // A link into the scratch area only opens on this machine, so sending it to others is useless.
  if (useSession.getState().workspace?.scratch) {
    toast(t("The scratch space can't do this. Create a workspace from it first."), {
      kind: 'warn',
      action: { label: t('Create a workspace from this…'), run: () => void startCreating() },
    });
    return;
  }
  const link = linkTo(item, example);
  if (link) await copyText(link, t('Link copied'));
}

/** Pasting an app link into the command palette only ever means opening it. */
export function readLink(text: string): TypedRow | null {
  const link = parseLink(text);
  if (!link) return null;
  const isHere = link.workspace === useSession.getState().workspace?.id;
  const node = isHere ? nodeOf(link.item) : undefined;
  return {
    title: node ? t('Open “{name}”', { name: nameOf(node) }) : t('Open this link'),
    detail: isHere ? '' : workspaceName(link.workspace),
    icon: Link,
    action: t('Open'),
    first: true,
    run: () => openLink(text),
  };
}

useOpenedLink.subscribe(({ link }) => {
  const kind = nodeOf(link?.item)?.kind;
  // Other kinds have no row in the collection tree.
  if (!link || !(isGroup(kind) || isItem(kind))) return;
  revealItem(link.item, link.example ? `${link.item}/${link.example}` : link.item);
});
