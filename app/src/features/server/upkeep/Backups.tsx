import { useState } from 'react';
import type { BackupFile, ServerStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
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

function Download({ start }: { start: () => Promise<unknown> }) {
  const run = useRowWork();
  return (
    <Button size="sm" onClick={() => run(start)}>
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
  const { automatic, folder, files, failure, leftAt } = status.backups;
  const make = async () => {
    setBusy('make');
    const done = await act(server, t("Couldn't back the server up"), () =>
      call('remote.backUp', { server }),
    );
    if (done) toast(t('Backed the server up'), { kind: 'ok' });
    await reload();
    setBusy(null);
  };
  const newest = async () => {
    setBusy('download');
    if (await download(server)) await reload();
    setBusy(null);
  };
  const one = async (file: BackupFile) => {
    if (await download(server, file.name)) await reload();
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
            onClick={() => void newest()}
          >
            {t('Download to this computer…')}
          </Button>
        </div>
      </div>
      <p className={own.line}>
        {automatic
          ? t('Made every night into {folder} on the server.', { folder })
          : t('Automatic backups are off. They go into {folder} on the server.', { folder })}{' '}
        {leftAt === null
          ? t('None has been copied away yet.')
          : t('Last copied away {when}.', { when: momentOf(leftAt) })}
      </p>
      <p className={own.line}>
        {t(
          "Whoever has the file can read the team's collections, but no password, sign-in key or sealed secret. The recovery code shown when the server was set up brings back the server's own keys.",
        )}
      </p>
      {failure && (
        <Banner kind="error">
          {t('The last automatic backup failed: {message}', {
            message: sentence(failure.message),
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
              <th aria-label={t('Actions')} />
            </>
          }
        >
          {(file, place) => (
            <Row key={file.id} name={momentOf(file.at)} place={place}>
              <td className={styles.nowrap}>{momentOf(file.at)}</td>
              <td className={`${styles.end} ${styles.nowrap}`}>{formatBytes(file.bytes)}</td>
              <td>
                <Tried sound={file.sound} />
              </td>
              <td className={styles.end}>
                <Download start={() => one(file)} />
              </td>
            </Row>
          )}
        </Rows>
      )}
    </section>
  );
}
