import { ExternalLink, Link2, Unlink } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { nameOf, nodeOf } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import type { MenuEntry } from '@/ui/Menu';
import { attempt } from './items';
import { pickOrigin } from './PickOrigin';
import { undoable } from './undo';

/** Những việc làm được với mối liên kết của một request đang theo request khác. */
export function linkMenu({ id, link }: TreeNode): MenuEntry[] {
  if (!link) return [];
  return [
    !link.lost && {
      label: t('Open original'),
      icon: ExternalLink,
      onSelect: () => openItem(link.to),
    },
    { label: t('Follow another request…'), icon: Link2, onSelect: () => void follow(id) },
    { label: t('Detach into its own request'), icon: Unlink, onSelect: () => void detach(id) },
  ];
}

/** Chọn một bản gốc khác. Phần viết riêng ở đây giữ nguyên. */
export async function follow(id: string): Promise<void> {
  const node = nodeOf(id);
  const old = node?.link;
  const to = node && (await pickOrigin(node));
  if (!node || !to || to === old?.to) return;
  const problem = t("Couldn't change the original");
  const done = await attempt(problem, async () => {
    await call('item.relink', { id, to });
    return true;
  });
  if (!done || !old || old.lost) return;
  const origin = namedOr(nodeOf(to)?.name);
  undoable(t('“{name}” now follows “{origin}”', { name: nameOf(node), origin }), () =>
    attempt(problem, () => call('item.relink', { id, to: old.to })),
  );
}

/** Giữ nguyên nội dung đang thấy, chỉ thôi theo bản gốc. */
export async function detach(id: string): Promise<void> {
  const node = nodeOf(id);
  if (!node) return;
  const change = (problem: string, work: Parameters<typeof amendItem<'request'>>[1]) =>
    attempt(problem, async () => {
      await amendItem<'request'>(id, work);
      return true;
    });
  let old: Parameters<Parameters<typeof amendItem<'request'>>[1]>[0]['link'] = null;
  const done = await change(t("Couldn't detach"), (doc) => {
    old ??= doc.link;
    return { ...doc, link: null };
  });
  if (!done) return;
  undoable(t('“{name}” is now its own request', { name: nameOf(node) }), () =>
    change(t("Couldn't undo"), (doc) => ({ ...doc, link: old ?? null })),
  );
}
