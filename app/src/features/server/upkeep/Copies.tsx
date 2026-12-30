import { useEffect, useState } from 'react';
import type { BackupCopies } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { fromEngine, sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { NumberField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { act } from '../confirm';
import { Answer } from '../Parts';
import type { Loaded } from '../remote';
import styles from '../server.module.css';
import { momentOf } from '../words';
import own from './upkeep.module.css';

const USUAL = 7;

/** A copy of the newest backup on this computer every day, without anyone remembering. */
export function Copies({
  server,
  copies,
  copied,
}: {
  server: string;
  copies: Loaded<BackupCopies | null>;
  copied: () => Promise<void>;
}) {
  const { reload } = copies;
  // The first copy, and each daily one, arrives on its own.
  useEffect(
    () =>
      onEngine('remotesChanged', () => {
        void reload();
        void copied();
      }),
    [reload, copied],
  );
  return (
    <section className={styles.section} aria-label={t('Copies on this computer')}>
      <h3 className={styles.subtitle}>{t('Copies on this computer')}</h3>
      <Answer from={copies}>
        {(found) => <Daily server={server} found={found} reload={reload} />}
      </Answer>
    </section>
  );
}

function lastCopy({ doneAt, file, error }: BackupCopies) {
  if (doneAt === null) return error === null ? t('Copying the first one…') : t('None yet');
  const when = momentOf(doneAt);
  // The folder may already have held the newest backup, so nothing was written.
  return file === null ? when : `${when} · ${file}`;
}

function Daily({
  server,
  found,
  reload,
}: {
  server: string;
  found: BackupCopies | null;
  reload: () => Promise<void>;
}) {
  const [busy, setBusy] = useState<'copy' | 'change' | null>(null);
  /** The count being typed; `undefined` shows the saved one. */
  const [typed, setTyped] = useState<number | null>();
  const on = found !== null && !found.stopped;
  const run = async (work: () => Promise<unknown>, kind: 'copy' | 'change' = 'change') => {
    setBusy(kind);
    await work();
    await reload();
    setBusy(null);
  };
  const turnOn = (folder: string, count: number) =>
    act(server, t("Couldn't turn the daily copies on"), () =>
      call('remote.keepBackupCopies', { server, folder, keep: count }),
    );
  const choose = async () => {
    const folder = await platform.pickFolder({
      title: t('Folder for the copies'),
      start: found?.folder,
    });
    if (folder) await run(() => turnOn(folder, found?.keep ?? USUAL));
  };
  const turnOff = () =>
    run(async () => {
      const done = await act(server, t("Couldn't turn the daily copies off"), () =>
        call('remote.stopBackupCopies', { server }),
      );
      if (done && !done.value.revoked) {
        const title = t("The server wasn't told. Revoke the key under API keys.");
        toast(title, { kind: 'warn' });
      }
    });
  const saveKeep = async () => {
    // Enter saves, and leaving the field right after must not save again.
    if (busy) return;
    if (found && typeof typed === 'number' && typed !== found.keep) {
      await run(() => turnOn(found.folder, typed));
    }
    setTyped(undefined);
  };
  const now = () =>
    run(async () => {
      const done = await act(server, t("Couldn't copy the backup"), () =>
        call('remote.copyBackupNow', { server }),
      );
      // Why it failed stays on the page.
      if (!done?.value || done.value.error !== null) return;
      const isNew = done.value.file !== found?.file;
      toast(isNew ? t('Copied the newest backup') : t('The newest backup is already here'), {
        kind: 'ok',
      });
    }, 'copy');
  return (
    <>
      <Switch
        label={t('Download one copy to this computer every day')}
        hint={t('While the app is open. The server gives it a key that can only back up.')}
        checked={on}
        disabled={busy === 'change'}
        onChange={(wanted) => void (wanted ? choose() : turnOff())}
      />
      {found?.stopped && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button
                size="sm"
                busy={busy === 'change'}
                onClick={() => void run(() => turnOn(found.folder, found.keep))}
              >
                {t('Turn on again')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={busy !== null}
                onClick={() => void turnOff()}
              >
                {t('Leave off')}
              </Button>
            </>
          }
        >
          {t('Stopped downloading backups: {why}', { why: fromEngine(found.error ?? '') })}
        </Banner>
      )}
      {on && found && (
        <div className={own.daily}>
          <span className={own.name}>{t('Folder')}</span>
          <span className={`${own.line} selectable`}>{found.folder}</span>
          <div className={`${styles.actions} ${own.deeds}`}>
            <Button
              size="sm"
              variant="ghost"
              onClick={() =>
                void attempt(t("Couldn't open the folder"), () => platform.reveal(found.folder))
              }
            >
              {t('Show in folder')}
            </Button>
            <Button size="sm" disabled={busy !== null} onClick={() => void choose()}>
              {t('Change folder…')}
            </Button>
          </div>
          <span className={own.name}>{t('Last copy')}</span>
          <span className={`${own.line} selectable`}>{lastCopy(found)}</span>
          <div className={`${styles.actions} ${own.deeds}`}>
            <Button
              size="sm"
              busy={busy === 'copy'}
              disabled={busy === 'change'}
              onClick={() => void now()}
            >
              {t('Copy now')}
            </Button>
          </div>
          {found.error && (
            <div className={own.wide}>
              <Banner kind="warn">{sentence(found.error)}</Banner>
            </div>
          )}
          <div className={own.wide}>
            <NumberField
              label={t('Copies to keep')}
              hint={t('When a new copy arrives, the oldest beyond this number are deleted.')}
              value={typed === undefined ? found.keep : typed}
              min={1}
              max={365}
              onChange={setTyped}
              onDone={() => void saveKeep()}
              onCancel={() => setTyped(undefined)}
            />
          </div>
        </div>
      )}
    </>
  );
}
