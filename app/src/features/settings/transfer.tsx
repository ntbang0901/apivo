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
    title: t('Export settings'),
    name: `${COMMAND}-settings.json`,
  });
  if (!path) return;
  await attempt(t("Couldn't export the settings"), async () => {
    // What was just adjusted may still be waiting to be written.
    await writeNow();
    await call('settings.export', { path });
    toast(t('Settings exported'), { kind: 'ok', description: path });
  });
}

/** The file may come from someone else, so always show what it changes before accepting. */
export async function importSettings(): Promise<void> {
  const [path] = await platform.pickFiles({ title: t('Import settings'), types: [JSON_FILE] });
  if (!path) return;
  const read = await attempt(t("Couldn't read the settings file"), async () => {
    await writeNow();
    return call('settings.read', { path });
  });
  if (!read) return;
  const changes = differences(useSettings.getState(), read.settings);
  if (changes.length === 0 && read.skipped.length === 0) {
    toast(t('This file matches your current settings'));
    return;
  }
  const isWanted = await openDialog<boolean>((close) => (
    <Review changes={changes} skipped={read.skipped} close={close} />
  ));
  if (isWanted) replaceSettings(read.settings, t('Settings imported'));
}

export async function resetSettings(): Promise<void> {
  const defaults = await attempt(t("Couldn't reset the settings"), () => call('settings.defaults'));
  if (defaults) replaceSettings(defaults, t('Every setting is back to its default'));
}

function replaceSettings(next: AppSettings, done: string): void {
  const before = useSettings.getState();
  // Having seen the introduction is not something users set, so resetting leaves it alone.
  changeSettings({ ...next, intro: before.intro });
  toast(done, {
    kind: 'ok',
    action: { label: t('Undo'), run: () => changeSettings(before) },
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
      title={t('Import settings')}
      description={
        changes.length > 0
          ? t('{count} {count:setting|settings} will change. The rest stay as they are.', {
              count: changes.length,
            })
          : t('Nothing will change.')
      }
      size="md"
      submitLabel={t('Import')}
      submitDisabled={changes.length === 0}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t("This version of the app doesn't understand these, so they are skipped: {names}", {
            names: skipped.join(', '),
          })}
        </Banner>
      )}
      <ul className={styles.changes}>
        {changes.map(({ path, title, before, after }) => (
          <li key={path}>
            <span>{title}</span>
            {(before || after) && (
              <span className={styles.values}>
                {before} <span aria-hidden>→</span> <span className="sr-only">{t('to§into')}</span>
                {after}
              </span>
            )}
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
