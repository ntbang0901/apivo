import { useState } from 'react';
import type { BackupFile, ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { fromEngine, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { act } from '../confirm';
import { Badge } from '../Parts';
import { Row, Rows, useRowWork } from '../Rows';
import styles from '../server.module.css';
import { momentOf } from '../words';
import { download } from './download';
import own from './upkeep.module.css';

function Tried({ sound }: { sound: boolean | null }) {
  if (sound === null) return <Badge kind="dim">{t('Not tried')}</Badge>;
  return sound ? (
    <Badge kind="ok">{t('Opens')}</Badge>
  ) : (
    <Badge kind="warn">{t("Doesn't open")}</Badge>
  );
}

type Take = (working: (busy: boolean) => void) => Promise<unknown>;

function Download({ take }: { take: Take }) {
  const run = useRowWork();
  const [busy, setBusy] = useState(false);
  return (
    <Button size="sm" busy={busy} onClick={() => run(() => take(setBusy))}>
      {t('Download…')}
    </Button>
  );
}

export function Backups({
  server,
  status,
  reload,
}: {
  server: string;
  status: ServerStatus;
  reload: () => Promise<void>;
}) {
  const [busy, setBusy] = useState<'make' | 'download' | null>(null);
  const [switching, setSwitching] = useState(false);
  const { automatic, folder, files, failure, leftAt, remind } = status.backups;
  const make = async () => {
    setBusy('make');
    const done = await act(server, t("Couldn't back the server up"), () =>
      call('remote.backUp', { server }),
    );
    if (done) toast(t('Backed the server up'), { kind: 'ok' });
    await reload();
    setBusy(null);
  };
  const take = async (working: (busy: boolean) => void, file?: BackupFile) => {
    if (await download(server, { working, ...(file && { name: file.name }) })) await reload();
  };
  const toggle = async (wanted: boolean) => {
    setSwitching(true);
    await act(server, t("Couldn't change the reminder"), () =>
      call('remote.setUpkeepSettings', { server, remind: wanted }),
    );
    await reload();
    setSwitching(false);
  };
  return (
    <section className={styles.section} aria-label={t('Backups')}>
      <div className={styles.heading}>
        <h3 className={styles.subtitle}>{t('Backups')}</h3>
        <div className={styles.actions}>
          <Button
            size="sm"
            busy={busy === 'make'}
            disabled={busy === 'download'}
            onClick={() => void make()}
          >
            {t('Back up now')}
          </Button>
          <Button
            size="sm"
            busy={busy === 'download'}
            disabled={busy === 'make'}
            onClick={() => void take((on) => setBusy(on ? 'download' : null))}
          >
            {t('Download newest…')}
          </Button>
        </div>
      </div>
      <p className={`${own.line} selectable`}>
        {automatic
          ? t('Made every night into {folder} on the server.', { folder })
          : t('Automatic backups are off. They go into {folder} on the server.', { folder })}{' '}
        {leftAt === null
          ? t('None has been copied off the server yet.')
          : t('Last copied off the server: {when}.', { when: momentOf(leftAt) })}
      </p>
      <p className={own.line}>
        {t(
          "Whoever has the file can read the team's collections, but no password, sign-in key or sealed secret. The recovery code shown when the server was set up brings back the server's own keys.",
        )}
      </p>
      {failure && (
        <Banner kind="error">
          {t('The last automatic backup failed: {message}', {
            message: fromEngine(failure.message),
          })}
        </Banner>
      )}
      {files.length === 0 ? (
        <p className={own.line}>{t('No backup yet.')}</p>
      ) : (
        <Rows
          items={files.map((file) => ({ ...file, id: file.name }))}
          head={
            <>
              <th>{t('Made')}</th>
              <th className={styles.end}>{t('Size')}</th>
              <th>{t('Can be opened')}</th>
              <th aria-label={t('Actions')} className={styles.wide} />
            </>
          }
        >
          {(file, place) => (
            <Row key={file.id} name={momentOf(file.at)} place={place}>
              <td>{momentOf(file.at)}</td>
              <td className={`${styles.end} ${styles.nowrap}`}>{formatBytes(file.bytes)}</td>
              <td>
                <Tried sound={file.sound} />
              </td>
              <td className={styles.end}>
                <Download take={(working) => take(working, file)} />
              </td>
            </Row>
          )}
        </Rows>
      )}
      <Switch
        label={t('Remind me when no backup leaves the server for a week')}
        checked={remind}
        disabled={switching}
        onChange={(wanted) => void toggle(wanted)}
      />
    </section>
  );
}
