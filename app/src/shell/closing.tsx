import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { hasUnsaved, shownName } from '@/state/drafts';
import { useSettings } from '@/state/settings';
import { removeTab, reopenClosedTab, type TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { save } from './saving';
import { kindOf } from './tabNames';

const unsavedName = ({ type, id }: TabData) => {
  const open = type === 'item' ? docOf(id) : undefined;
  return open && hasUnsaved(open) ? shownName(open) : null;
};

/** Đóng tab, hỏi trước nếu có thay đổi chưa lưu. `false` khi người dùng đổi ý. */
export async function closeTabs(tabs: TabData[]): Promise<boolean> {
  for (const kind of new Set(tabs.map(kindOf))) {
    const own = tabs.filter((tab) => kindOf(tab) === kind);
    if (kind?.leave && !(await kind.leave(own))) return false;
  }
  const unsaved = tabs.filter((tab) => unsavedName(tab) !== null);
  if (unsaved.length && useSettings.getState().confirmClose) {
    const names = unsaved.map((tab) => unsavedName(tab) ?? '');
    const answer = await openDialog<Answer>((close) => <Unsaved names={names} close={close} />);
    if (!answer) return false;
    if (answer === 'save') {
      for (const { id } of unsaved) if (!(await save(id))) return false;
    }
  }
  const keeps = !useSettings.getState().confirmClose;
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
