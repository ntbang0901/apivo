import type { ItemTree } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { leftBehind } from '@/features/parts/leftBehind';
import { saveFirst } from '@/features/parts/saveFirst';
import { currentLanguage, t } from '@/i18n';
import { goTo } from '@/state/links';
import { useSession } from '@/state/session';
import { isItem, nodeOf, reloadTree } from '@/state/tree';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { SaveTemplateDialog } from './SaveTemplateDialog';
import { TemplateDialog } from './TemplateDialog';

export async function chooseTemplate(first?: string): Promise<void> {
  await openDialog((close) => <TemplateDialog first={first ?? null} close={close} />);
}

export async function saveAsTemplate(collection: string): Promise<void> {
  if (!(await saveFirst([collection], t('A template only takes what has been saved.')))) return;
  const name = nodeOf(collection)?.name ?? '';
  const words = await openDialog<{ name: string; about: string }>((close) => (
    <SaveTemplateDialog initial={name} close={close} />
  ));
  if (!words) return;
  const saved = await attempt(t("Couldn't save the template"), () =>
    call('template.save', { item: collection, ...words }),
  );
  if (!saved) return;
  toast(t('Saved the template “{name}”', { name: words.name }), {
    kind: 'ok',
    description: saved.blanked.length
      ? t('Left blank what looked secret: {names}.', { names: saved.blanked.join(', ') })
      : undefined,
    action: { label: t('View template'), run: () => void chooseTemplate(saved.id) },
  });
}

const firstRequest = ({ id, doc, children }: ItemTree): string | null => {
  if (isItem(doc.kind)) return id;
  for (const child of children) {
    const found = firstRequest(child);
    if (found) return found;
  }
  return null;
};

/** Tạo xong thì mở luôn request đầu tiên, vì việc kế tiếp của người dùng là gửi thử. */
export async function createFrom(
  template: string,
  name: string,
  values: Record<string, string>,
): Promise<boolean> {
  const done = await attempt(t("Couldn't create it"), async () => {
    const { id, kept } = await call('template.use', {
      id: template,
      name,
      values,
      language: currentLanguage(),
    });
    const left = leftBehind([], 0, kept);
    // Người dùng phải đọc hết hai đường dẫn rồi mới biết kiểm cái gì.
    if (left) toast(left, { kind: 'warn', timeout: 12_000 });
    const tree = await call('item.tree', { id });
    await reloadTree();
    const workspace = useSession.getState().workspace?.id ?? '';
    await goTo({ workspace, item: firstRequest(tree) ?? id, example: null });
    return true;
  });
  return done !== null;
}
