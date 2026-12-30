import { useState } from 'react';
import type { KeyInfo, NewKey } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { confirm, openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { act } from './confirm';
import { Doing, openThen } from './Doing';
import { showToken } from './NewKey';
import styles from './server.module.css';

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

export const rotateKey = (server: string, item: KeyInfo): Promise<boolean> =>
  openThen<NewKey>((close) => <Rotate server={server} item={item} close={close} />, showToken);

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

/** The most the server revokes in one call. */
const AT_ONCE = 500;

/** Revokes the keys once the person agrees, which `started` is told. Whether anything was revoked. */
export async function revokeChosen(
  server: string,
  list: KeyInfo[],
  started?: () => void,
): Promise<boolean> {
  const [only] = list;
  const agreed = await confirm({
    title:
      list.length === 1 && only
        ? t('Revoke the key “{name}”?', { name: only.name })
        : t('Revoke {count} keys?', { count: list.length }),
    message: t("Whatever uses it is refused from the next call on. This can't be undone."),
    confirmLabel: list.length === 1 ? t('Revoke key') : t('Revoke keys'),
    danger: true,
  });
  if (!agreed) return false;
  started?.();
  let count = 0;
  for (let at = 0; at < list.length; at += AT_ONCE) {
    const ids = list.slice(at, at + AT_ONCE).map((key) => key.id);
    const revoked = await act(server, t("Couldn't revoke"), () =>
      call('remote.revokeKeys', { server, ids, all: false, confirm: '' }),
    );
    if (!revoked) break;
    count += revoked.value.revoked;
  }
  if (count) toast(t('Revoked {count} {count:key|keys}', { count }), { kind: 'ok' });
  return count > 0;
}
