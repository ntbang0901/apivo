import { MoreHorizontal } from 'lucide-react';
import { useState } from 'react';
import type { KeyInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { toast } from '@/ui/toast';
import { act } from './confirm';
import { revokeChosen, rotateKey } from './keyActions';
import { type KeyState, stateOf } from './keyWords';
import { Badge } from './Parts';
import { useRowWork } from './Rows';
import { useRemote } from './remote';
import styles from './server.module.css';

export function KeyBadge({ state }: { state: KeyState }) {
  if (state === 'off') return <Badge kind="dim">{t('Disabled')}</Badge>;
  if (state === 'expired') return <Badge kind="warn">{t('Expired')}</Badge>;
  return null;
}

export function KeyMenu({
  server,
  item,
  now,
  mayRotate,
  done,
}: {
  server: string;
  item: KeyInfo;
  now: number;
  mayRotate: boolean;
  done: () => Promise<unknown>;
}) {
  const run = useRowWork();
  const state = stateOf(item, now);
  const turn = async (off: boolean) => {
    await act(server, t("Couldn't change the key"), () =>
      call('remote.changeKey', { server, key: item.id, off }),
    );
    await done();
  };
  const rename = async () => {
    const title = t('Rename the key “{name}”', { name: item.name });
    const submitLabel = t('Rename');
    const name = await ask({ title, label: t('Key name'), initial: item.name, submitLabel });
    if (name === null || name === item.name) return;
    await act(server, t("Couldn't change the key"), () =>
      call('remote.changeKey', { server, key: item.id, name }),
    );
    await done();
  };
  const entries: MenuEntry[] = [
    mayRotate &&
      state === 'active' && {
        label: t('Rotate…'),
        onSelect: () => run(async () => (await rotateKey(server, item)) && done()),
      },
    { label: t('Rename…'), onSelect: () => run(rename) },
    state === 'active' && { label: t('Disable'), onSelect: () => run(() => turn(true)) },
    state === 'off' && { label: t('Enable'), onSelect: () => run(() => turn(false)) },
    {
      label: t('Revoke…'),
      danger: true,
      onSelect: () => run(async () => (await revokeChosen(server, [item])) && done()),
    },
  ];
  return (
    <Menu items={entries} align="end">
      <IconButton
        size="sm"
        icon={MoreHorizontal}
        label={t('Actions for {name}', { name: item.name })}
      />
    </Menu>
  );
}

const LIMITS = [30, 90, 180, 365];

/** The longest life the team gives a new key. */
export function Policy({ server }: { server: string }) {
  const policy = useRemote(`${server}/policy`, () => call('remote.keyPolicy', { server }));
  const [next, setNext] = useState<number | null>(null);
  if (policy.problem && !policy.data) return null;
  const current = next ?? policy.data?.maxDays;
  const values = [...new Set([0, ...LIMITS, current ?? 0])].sort((a, b) => a - b);
  return (
    // Its room is kept while the server is asked, as it stands in a row with the filters.
    <div className={styles.actions} style={{ visibility: policy.data ? undefined : 'hidden' }}>
      <span className={styles.dim}>{t('New keys last at most')}</span>
      <Select
        size="sm"
        className={styles.limit}
        label={t('New keys last at most')}
        value={current ?? 0}
        options={values.map((value) => ({
          value,
          label: value ? t('{count} {count:day|days}', { count: value }) : t('No limit'),
        }))}
        onChange={async (value) => {
          if (next !== null || value === (current ?? 0)) return;
          setNext(value);
          const saved = await act(server, t("Couldn't change the limit"), () =>
            call('remote.setKeyPolicy', { server, maxDays: value || null }),
          );
          if (saved) toast(t('Saved. Keys made earlier keep their expiry.'), { kind: 'ok' });
          await policy.reload();
          setNext(null);
        }}
      />
    </div>
  );
}
