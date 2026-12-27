import { t } from '@/i18n';
import { forgetDoc } from '@/state/docs';
import { hasUnsaved, shownName } from '@/state/drafts';
import { itemOf, openOf } from '@/state/examples';
import { useSettings } from '@/state/settings';
import { isElsewhere, removeTab, reopenClosedTab, type TabData } from '@/state/tabs';
import { nameOf } from '@/state/tree';
import { undoable } from '@/state/undo';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { putBack, snapshot } from './reopen';
import { save } from './saving';
import { kindOf, tabName } from './tabNames';

/**
 * Những phần tử sẽ mất chữ chưa lưu khi đóng các tab này. Còn tab khác đang sửa cùng phần tử thì chữ đó
 * vẫn còn.
 */
function endangered(tabs: TabData[]): TabData[] {
  const found = new Map<string, TabData>();
  for (const tab of tabs) {
    const open = openOf(tab);
    if (open && hasUnsaved(open) && !isElsewhere(tab, tabs)) found.set(open.id, tab);
  }
  return [...found.values()];
}

const nameIn = (tab: TabData): string => {
  const open = openOf(tab);
  return open ? nameOf({ id: open.id, name: shownName(open) }) : '';
};

/**
 * Đóng tab, hỏi trước nếu có thay đổi chưa lưu. `false` khi người dùng đổi ý. Không hỏi thì thay đổi được
 * giữ lại, mở lại tab là thấy tiếp.
 */
export async function closeTabs(
  tabs: TabData[],
  asks = useSettings.getState().confirmClose,
): Promise<boolean> {
  for (const kind of new Set(tabs.map(kindOf))) {
    const own = tabs.filter((tab) => kindOf(tab) === kind);
    if (kind?.leave && !(await kind.leave(own))) return false;
  }
  const unsaved = endangered(tabs);
  let answer: Answer | undefined;
  if (unsaved.length && asks) {
    const names = unsaved.map(nameIn);
    answer = await openDialog<Answer>((close) => <Unsaved names={names} close={close} />);
    if (!answer) return false;
    if (answer === 'save') {
      for (const tab of unsaved) if (!(await save(itemOf(tab) ?? ''))) return false;
    }
  }
  const keeps = !asks;
  // Bỏ thay đổi là mất chữ, nên phải lấy lại được.
  if (answer === 'discard') offerUndo(tabs);
  for (const tab of tabs) removeTab(tab, keeps);
  if (keeps && unsaved.length) {
    toast(t('Đã giữ lại thay đổi chưa lưu của {count} tab', { count: unsaved.length }), {
      description: t('Mở lại tab là thấy tiếp.'),
      action: {
        label: t('Mở lại'),
        run: () => unsaved.forEach((tab) => void reopenClosedTab(tab)),
      },
    });
  }
  return true;
}

/** Gọi trước khi đóng: báo một lần, kèm nút đặt mọi thứ về như cũ. */
function offerUndo(tabs: TabData[]): void {
  const closing = snapshot(tabs);
  const [only] = tabs;
  const title =
    tabs.length === 1 && only
      ? t('Đã đóng {name}', { name: nameIn(only) || tabName(only) })
      : t('Đã bỏ {count} tab', { count: tabs.length });
  undoable(title, () => putBack(closing));
}

/**
 * Bỏ hẳn những tab đang sửa dở mà không hỏi: mục đã lưu thì mất thay đổi, nháp thì mất cả. Hoàn tác
 * lấy lại được.
 */
export function discardTabs(tabs: TabData[]): void {
  offerUndo(tabs);
  for (const tab of tabs) {
    const open = openOf(tab);
    const isShared = isElsewhere(tab, tabs);
    removeTab(tab);
    if (!open || isShared) continue;
    forgetDoc(open.id);
  }
}

type Answer = 'save' | 'discard';

function Unsaved({ names, close }: { names: string[]; close: (answer?: Answer) => void }) {
  const [first = ''] = names;
  const one = names.length === 1;
  return (
    <Dialog
      title={one ? t('Lưu “{name}” trước khi đóng?', { name: first }) : t('Lưu trước khi đóng?')}
      description={
        one
          ? t('Không lưu thì những gì vừa sửa sẽ mất.')
          : t('{count} tab có thay đổi chưa lưu. Không lưu thì những gì vừa sửa sẽ mất.', {
              count: names.length,
            })
      }
      submitLabel={one ? t('Lưu') : t('Lưu tất cả')}
      extra={<Button onClick={() => close('discard')}>{t('Không lưu')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('save')}
    >
      {!one && (
        <ul>
          {names.map((name, index) => (
            <li key={`${index} ${name}`}>{name}</li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}
