import { Link } from 'lucide-react';
import { workspaceName } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import type { TypedRow } from '@/shell/registry';
import { linkTo, openLink, parseLink, useOpenedLink } from '@/state/links';
import { useSession } from '@/state/session';
import { isGroup, isItem, nameOf, nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { revealItem } from './view';

/** Chép link mở thẳng tới phần tử, hoặc tới một ví dụ bên trong nó. */
export async function copyLink(item: string, example?: string): Promise<void> {
  const link = linkTo(item, example);
  if (link) await copyText(link, t('Đã sao chép link'));
}

/** Dán link của app vào bảng lệnh thì việc duy nhất muốn làm là mở nó. */
export function readLink(text: string): TypedRow | null {
  const link = parseLink(text);
  if (!link) return null;
  const isHere = link.workspace === useSession.getState().workspace?.id;
  const node = isHere ? nodeOf(link.item) : undefined;
  return {
    title: node ? t('Mở “{name}”', { name: nameOf(node) }) : t('Mở link này'),
    detail: isHere ? '' : workspaceName(link.workspace),
    icon: Link,
    action: t('Mở'),
    first: true,
    run: () => openLink(text),
  };
}

useOpenedLink.subscribe(({ link }) => {
  const kind = nodeOf(link?.item)?.kind;
  // Các loại khác không có dòng nào trong cây collection.
  if (!link || !(isGroup(kind) || isItem(kind))) return;
  revealItem(link.item, link.example ? `${link.item}/${link.example}` : link.item);
});
