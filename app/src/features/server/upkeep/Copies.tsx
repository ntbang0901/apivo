import { useEffect, useState } from 'react';
import type { BackupCopies } from '@/engine/api';
import { call } from '@/engine/client';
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
import { useRemote } from '../remote';
import styles from '../server.module.css';
import { momentOf } from '../words';
import own from './upkeep.module.css';

const USUAL = 7;

/** A copy of the newest backup on this computer every day, without anyone remembering. */
export function Copies({ server, copied }: { server: string; copied: () => Promise<void> }) {
  const copies = useRemote(`${server}/copies`, () => call('remote.backupCopies', { server }));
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

function lastCopy({ doneAt, file }: BackupCopies) {
  if (doneAt === null) return t('No copy yet.');
  const when = momentOf(doneAt);
  // The folder may already have held the newest backup, so nothing was written.
  return file === null
    ? t('Last copy {when}.', { when })
    : t('Last copy {when}: {file}', { when, file });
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
  const [busy, setBusy] = useState(false);
  /** The count being typed; `undefined` shows the saved one. */
  const [typed, setTyped] = useState<number | null>();
  const on = found !== null && !found.stopped;
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    await work();
    await reload();
    setBusy(false);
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
  const saveKeep = () => {
    if (!found || typed === undefined || typed === null || typed === found.keep) {
      return setTyped(undefined);
    }
    void run(() => turnOn(found.folder, typed)).then(() => setTyped(undefined));
  };
  const now = () =>
    run(() =>
      act(server, t("Couldn't copy the backup"), () => call('remote.copyBackupNow', { server })),
    );
  return (
    <>
      <Switch
        label={t('Download one copy to this computer every day')}
        hint={t('While the app is open. The server gives it a key that can only back up.')}
        checked={on}
        disabled={busy}
        onChange={(wanted) => void (wanted ? choose() : turnOff())}
      />
      {found?.stopped && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button
                size="sm"
                busy={busy}
                onClick={() => void run(() => turnOn(found.folder, found.keep))}
              >
                {t('Turn on again')}
              </Button>
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => void turnOff()}>
                {t('Remove')}
              </Button>
            </>
          }
        >
          {t('Stopped downloading backups: {why}', { why: fromEngine(found.error ?? '') })}
        </Banner>
      )}
      {on && found && (
        <div className={own.daily}>
          <p className={`${own.line} selectable`}>{t('Into {folder}', { folder: found.folder })}</p>
          <div className={styles.actions}>
            <Button size="sm" disabled={busy} onClick={() => void choose()}>
              {t('Change folder…')}
            </Button>
            <Button size="sm" busy={busy} onClick={() => void now()}>
              {t('Copy now')}
            </Button>
          </div>
          <div className={own.number}>
            <NumberField
              label={t('Copies to keep')}
              value={typed === undefined ? found.keep : typed}
              min={1}
              max={365}
              onChange={setTyped}
              onDone={saveKeep}
            />
          </div>
          <p className={own.line}>{lastCopy(found)}</p>
          {found.error && <Banner kind="warn">{sentence(found.error)}</Banner>}
        </div>
      )}
    </>
  );
}
