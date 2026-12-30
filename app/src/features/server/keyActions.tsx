import { useState } from 'react';
import type { KeyInfo, NewKey } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { guarded } from './confirm';
import { showToken } from './NewKey';
import styles from './server.module.css';

/** A dialog that runs `work` on submit and stays open, saying why, when it fails. */
function Doing<T>({
  server,
  work,
  close,
  ready = true,
  children,
  ...words
}: {
  server: string;
  title: string;
  description: string;
  submitLabel: string;
  danger?: boolean;
  ready?: boolean;
  work: () => Promise<T>;
  close: (result?: T) => void;
  children: React.ReactNode;
}) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      const done = await guarded(server, work);
      if (done) close(done.value);
      else setBusy(false);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      {...words}
      size="md"
      busy={busy}
      submitDisabled={!ready}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        {children}
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}

function Rotate({
  server,
  item,
  close,
}: {
  server: string;
  item: KeyInfo;
  close: (made?: NewKey) => void;
}) {
  const [grace, setGrace] = useState('24');
  return (
    <Doing
      server={server}
      title={t('Rotate the key “{name}”', { name: item.name })}
      description={t('You get a new token. The old one can keep working while you replace it.')}
      submitLabel={t('Rotate')}
      work={() => call('remote.rotateKey', { server, key: item.id, graceHours: Number(grace) })}
      close={close}
    >
      <div className={styles.field}>
        <span>{t('Old token keeps working for')}</span>
        <Segmented
          size="md"
          label={t('Old token keeps working for')}
          value={grace}
          options={[
            { value: '0', label: t('Not at all') },
            { value: '24', label: t('24 hours') },
            { value: '72', label: t('72 hours') },
          ]}
          onChange={setGrace}
        />
      </div>
    </Doing>
  );
}

export async function rotateKey(server: string, item: KeyInfo): Promise<boolean> {
  const made = await openDialog<NewKey>((close) => (
    <Rotate server={server} item={item} close={close} />
  ));
  if (!made) return false;
  void showToken(made);
  return true;
}

/** The word to type. Kept in English in every language, as the server asks for exactly this. */
const WORD = 'revoke';

function RevokeAll({
  server,
  count,
  close,
}: {
  server: string;
  count: number;
  close: (revoked?: number) => void;
}) {
  const [typed, setTyped] = useState('');
  return (
    <Doing
      server={server}
      title={t('Revoke every key of the team?')}
      description={t(
        "All {count} {count:key stops|keys stop} working at once, pipelines included. This can't be undone.",
        { count },
      )}
      submitLabel={t('Revoke all keys')}
      danger
      ready={typed === WORD}
      work={async () => {
        const done = await call('remote.revokeKeys', {
          server,
          ids: [],
          all: true,
          confirm: typed,
        });
        return done.revoked;
      }}
      close={close}
    >
      <TextField
        label={t('Type {word} to confirm', { word: WORD })}
        data-first-focus
        mono
        value={typed}
        onChange={setTyped}
      />
    </Doing>
  );
}

export async function revokeEverything(server: string, count: number): Promise<boolean> {
  const revoked = await openDialog<number>((close) => (
    <RevokeAll server={server} count={count} close={close} />
  ));
  if (revoked === undefined) return false;
  toast(t('Revoked {count} {count:key|keys}', { count: revoked }), { kind: 'ok' });
  return true;
}
