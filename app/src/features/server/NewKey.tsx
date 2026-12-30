import { Vault } from 'lucide-react';
import { useState } from 'react';
import { APP_NAME, COMMAND } from '@/brand/name';
import type { NewKey as Made } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { keepInVault } from '@/features/parts/keepInVault';
import { t } from '@/i18n';
import { nameOf, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { guarded } from './confirm';
import { actsName } from './keyWords';
import { useRemote } from './remote';
import { loseIt, Secret } from './Secret';
import styles from './server.module.css';
import { dateOf } from './words';

/** The one time a token is on screen: copy it or keep it in the vault. */
function Token({ made, close }: { made: Made; close: () => void }) {
  const [kept, setKept] = useState(false);
  const leave = async () => {
    if (kept || (await loseIt(t('This key')))) close();
  };
  return (
    <Dialog
      title={t('Copy the key “{name}” now', { name: made.key.name })}
      description={t('It is shown only this once. In a pipeline, set it as {variable}.', {
        variable: `${APP_NAME.toUpperCase()}_TOKEN`,
      })}
      size="md"
      cancelLabel={t('Done')}
      steady
      onClose={() => void leave()}
      submitLabel={t('Copy key')}
      onSubmit={() => {
        void copyText(made.token);
        setKept(true);
      }}
      extra={
        <Button
          icon={Vault}
          onClick={async () => {
            await keepInVault({ name: `${COMMAND}-${made.key.name}`, value: made.token });
            setKept(true);
          }}
        >
          {t('Save to vault…')}
        </Button>
      }
    >
      <div className={styles.form}>
        <Secret label={t('Key')} value={made.token} />
        <span className={styles.dim}>
          {made.key.expiresAt === null
            ? t('It never expires.')
            : t('It stops working on {date}.', { date: dateOf(made.key.expiresAt) })}
        </span>
      </div>
    </Dialog>
  );
}

export const showToken = (made: Made): Promise<unknown> =>
  openDialog((close) => <Token made={made} close={close} />);

const LIVES = [30, 60, 90, 180, 365];

/** The account the key is for, when it isn't one's own. */
type Owner = { id: string; name: string };

function NewKeyForm({
  server,
  service,
  close,
}: {
  server: string;
  service?: Owner;
  close: (made?: Made) => void;
}) {
  const workspaces = useRemote(server, () => call('remote.workspaces', { server }));
  const policy = useRemote(`${server}/policy`, () => call('remote.keyPolicy', { server }));
  const nodes = useTree((state) => state.nodes);
  const collectionIds = useTree((state) => state.collections);
  const [name, setName] = useState('');
  const [acts, setActs] = useState('read');
  const [workspace, setWorkspace] = useState('');
  const [root, setRoot] = useState('');
  const [life, setLife] = useState<string>('90');
  const [date, setDate] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const longest = policy.data?.maxDays ?? null;
  const lives = LIVES.filter((days) => longest === null || days <= longest);
  if (longest !== null && !lives.includes(longest)) lives.push(longest);
  const chosenLife =
    life === 'custom' || lives.map(String).includes(life) ? life : String(lives.at(-1));
  // Only the open workspace's collections can be listed, so only it can narrow a key to one.
  const collections = workspaces.data?.find((one) => one.id === workspace)?.here
    ? collectionIds.flatMap((id) => (nodes[id] ? [{ value: id, label: nameOf(nodes[id]) }] : []))
    : [];
  const days =
    life === 'never'
      ? null
      : chosenLife === 'custom'
        ? Math.ceil((new Date(`${date}T23:59:59`).getTime() - Date.now()) / 86_400_000)
        : Number(chosenLife);
  const ready = name.trim() !== '' && (days === null || days >= 1);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    const limits = {
      ...(acts && { acts }),
      ...(workspace && { workspace }),
      ...(workspace && root && { root }),
    };
    try {
      const made = await guarded(server, () =>
        call('remote.newKey', {
          server,
          name,
          limits,
          days: life === 'never' ? null : days,
          service: service?.id,
        }),
      );
      if (made) close(made.value);
      else setBusy(false);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={service ? t('New key for {name}', { name: service.name }) : t('New API key')}
      description={
        service
          ? t('It can never do more than the service account can.')
          : t('For a pipeline or a script. It can never do more than you can.')
      }
      size="md"
      submitLabel={t('Create key')}
      submitDisabled={!ready}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        <TextField
          label={t('Key name')}
          data-first-focus
          placeholder={t('CI for Orders')}
          value={name}
          onChange={setName}
        />
        <div className={styles.field}>
          <span>{t('Permissions')}</span>
          <Select
            label={t('Permissions')}
            value={acts}
            options={['read', 'run', 'write', ''].map((value) => ({
              value,
              label: actsName(value || undefined),
            }))}
            onChange={setActs}
          />
        </div>
        <div className={styles.field}>
          <span>{t('Where it works')}</span>
          <Select
            label={t('Where it works')}
            value={workspace}
            options={[
              { value: '', label: t('All workspaces') },
              ...(workspaces.data ?? []).map((one) => ({
                value: one.id,
                label: one.name ?? one.id,
              })),
            ]}
            onChange={(next) => {
              setWorkspace(next);
              setRoot('');
            }}
          />
          {collections.length > 0 && (
            <Select
              label={t('Collection')}
              value={root}
              options={[{ value: '', label: t('Every collection') }, ...collections]}
              onChange={setRoot}
            />
          )}
        </div>
        <div className={styles.field}>
          <span>{t('Expires')}</span>
          <Select
            label={t('Expires')}
            value={life === 'never' ? 'never' : chosenLife}
            options={[
              ...lives.map((value) => ({
                value: String(value),
                label: t('In {count} {count:day|days}', { count: value }),
              })),
              { value: 'custom', label: t('On a date…') },
              ...(longest === null ? [{ value: 'never', label: t('Never§expiry') }] : []),
            ]}
            onChange={setLife}
          />
          {chosenLife === 'custom' && life !== 'never' && (
            <input
              type="date"
              className={styles.date}
              aria-label={t('Expiry date')}
              value={date}
              onChange={(event) => setDate(event.target.value)}
            />
          )}
          {longest !== null && (
            <span className={styles.dim}>
              {t('The team allows {count} {count:day|days} at most.', { count: longest })}
            </span>
          )}
        </div>
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}

export async function newKey(server: string, service?: Owner): Promise<boolean> {
  const made = await openDialog<Made>((close) => (
    <NewKeyForm server={server} service={service} close={close} />
  ));
  if (!made) return false;
  void showToken(made);
  return true;
}
