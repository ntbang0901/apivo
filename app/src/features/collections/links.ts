import { t } from '@/i18n';
import { linkTo, useOpenedLink } from '@/state/links';
import { nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import { revealItem } from './view';

/** Chép link mở thẳng tới phần tử, hoặc tới một mẫu bên trong nó. */
export async function copyLink(item: string, example?: string): Promise<void> {
  const link = linkTo(item, example);
  if (link) await copyText(link, t('Đã sao chép link'));
}

useOpenedLink.subscribe(({ link }) => {
  if (!link || nodeOf(link.item)?.kind === 'environment') return;
  revealItem(link.item, link.example ? `${link.item}/${link.example}` : link.item);
});
