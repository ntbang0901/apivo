import { COMMAND } from '@/brand/name';
import type { AppSettings, ReadSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { writeNow } from '@/state/later';
import { changeSettings, useSettings } from '@/state/settings';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { type Difference, differences } from './catalog';
import styles from './transfer.module.css';

const JSON_FILE = { name: 'JSON', extensions: ['json'] };

export async function exportSettings(): Promise<void> {
  const path = await platform.pickSavePath({
    title: t('Xuất cài đặt'),
    name: `${COMMAND}-settings.json`,
  });
  if (!path) return;
  await attempt(t('Chưa xuất được cài đặt'), async () => {
    // Thứ vừa chỉnh có thể còn đang chờ ghi.
    await writeNow();
    await call('settings.export', { path });
    toast(t('Đã xuất cài đặt'), { kind: 'ok', description: path });
  });
}

/** File có thể do người khác đưa, nên luôn cho xem nó đổi những gì trước khi nhận. */
export async function importSettings(): Promise<void> {
  const [path] = await platform.pickFiles({ title: t('Nhập cài đặt'), types: [JSON_FILE] });
  if (!path) return;
  const read = await attempt(t('Chưa đọc được file cài đặt'), async () => {
    await writeNow();
    return call('settings.read', { path });
  });
  if (!read) return;
  const changes = differences(useSettings.getState(), read.settings);
  if (changes.length === 0 && read.skipped.length === 0) {
    toast(t('File này giống hệt cài đặt đang dùng'));
    return;
  }
  const isWanted = await openDialog<boolean>((close) => (
    <Review changes={changes} skipped={read.skipped} close={close} />
  ));
  if (isWanted) replaceSettings(read.settings, t('Đã nhập cài đặt'));
}

export async function resetSettings(): Promise<void> {
  const defaults = await attempt(t('Chưa đặt lại được cài đặt'), () => call('settings.defaults'));
  if (defaults) replaceSettings(defaults, t('Mọi cài đặt đã về mặc định'));
}

function replaceSettings(next: AppSettings, done: string): void {
  const before = useSettings.getState();
  // Đã xem giới thiệu hay chưa không phải thứ người dùng chỉnh, nên đặt lại không đụng tới.
  changeSettings({ ...next, intro: before.intro });
  toast(done, {
    kind: 'ok',
    action: { label: t('Hoàn tác'), run: () => changeSettings(before) },
  });
}

interface ReviewProps {
  changes: Difference[];
  skipped: ReadSettings['skipped'];
  close: (isWanted: boolean) => void;
}

function Review({ changes, skipped, close }: ReviewProps) {
  return (
    <Dialog
      title={t('Nhập cài đặt')}
      description={
        changes.length > 0
          ? t('{count} mục sẽ đổi. Những mục khác giữ nguyên.', { count: changes.length })
          : t('Không có mục nào đổi.')
      }
      size="md"
      submitLabel={t('Nhập')}
      submitDisabled={changes.length === 0}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t('Bản app này không hiểu, nên bỏ qua: {names}', { names: skipped.join(', ') })}
        </Banner>
      )}
      <ul className={styles.changes}>
        {changes.map(({ path, title, before, after }) => (
          <li key={path}>
            <span>{title}</span>
            {(before || after) && (
              <span className={styles.values}>
                {before} <span aria-hidden>→</span> <span className="sr-only">{t('thành')}</span>
                {after}
              </span>
            )}
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
