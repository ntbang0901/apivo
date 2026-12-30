import { Vault } from 'lucide-react';
import { useState } from 'react';
import { APP_NAME, COMMAND } from '@/brand/name';
import type { NewKey as Made } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { keepInVault } from '@/features/parts/keepInVault';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { CollectionSelect } from './CollectionSelect';
import { Doing, openThen } from './Doing';
import { actsName } from './keyWords';
import { DateField } from './Parts';
import { useRemote } from './remote';
import { loseIt, Secret } from './Secret';
import styles from './server.module.css';
import { dateOf, dayOf } from './words';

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
      onSubmit={async () => {
        if (await copyText(made.token)) setKept(true);
      }}
      extra={
        <Button
          icon={Vault}
          onClick={async () => {
            const name = `${COMMAND}-${made.key.name}`;
            if (await keepInVault({ name, value: made.token })) setKept(true);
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

const DAY = 86_400_000;

/** Whole days until the key ends, on the day picked and never after it. */
const daysUntil = (day: string) =>
  day ? Math.floor((new Date(`${day}T23:59:59`).getTime() - Date.now()) / DAY) : 0;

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
  const workspaces = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
  const policy = useRemote(`${server}/policy`, () => call('remote.keyPolicy', { server }));
  const [name, setName] = useState('');
  const [acts, setActs] = useState('read');
  const [workspace, setWorkspace] = useState('');
  const [root, setRoot] = useState('');
  const [life, setLife] = useState<string>('90');
  const [date, setDate] = useState('');
  const now = useToday();
  const longest = policy.data?.maxDays ?? null;
  const lives = LIVES.filter((days) => longest === null || days <= longest);
  if (longest !== null && !lives.includes(longest)) lives.push(longest);
  const chosenLife =
    life === 'custom' || lives.map(String).includes(life) ? life : String(lives.at(-1));
  const days =
    life === 'never' ? null : chosenLife === 'custom' ? daysUntil(date) : Number(chosenLife);
  const isTooSoon = days !== null && days < 1;
  const isTooLong = longest !== null && days !== null && days > longest;
  const ready = name.trim() !== '' && !isTooSoon && !isTooLong;
  const make = () =>
    call('remote.newKey', {
      server,
      name,
      limits: {
        ...(acts && { acts }),
        ...(workspace && { workspace }),
        ...(workspace && root && { root }),
      },
      days,
      service: service?.id,
    });
  return (
    <Doing
      server={server}
      title={service ? t('New key for {name}', { name: service.name }) : t('New API key')}
      description={
        service
          ? t('It can never do more than the service account can.')
          : t('For a pipeline or a script. It can never do more than you can.')
      }
      submitLabel={t('Create key')}
      ready={ready}
      work={make}
      close={close}
    >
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
        {workspace && (
          <CollectionSelect
            key={workspace}
            server={server}
            workspace={workspace}
            value={root}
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
          onChange={(next) => {
            // Starts from the life shown a moment ago, so the date is there to be adjusted.
            if (next === 'custom') setDate(dayOf(Date.now() + (days ?? 90) * DAY));
            setLife(next);
          }}
        />
        {chosenLife === 'custom' && life !== 'never' && (
          <DateField
            label={t('Expiry date')}
            hideLabel
            value={date}
            min={dayOf(now + DAY)}
            max={longest === null ? undefined : dayOf(now + longest * DAY)}
            onChange={setDate}
          />
        )}
        <span className={styles.dim} role="status" data-wrong={isTooSoon || isTooLong || undefined}>
          {[
            isTooSoon
              ? t('Pick a day after today.')
              : days === null
                ? t('It never expires.')
                : !isTooLong &&
                  t('It stops working on {date}.', { date: dateOf(now + days * DAY) }),
            longest !== null &&
              t('The team allows {count} {count:day|days} at most.', { count: longest }),
          ]
            .filter(Boolean)
            .join(' ')}
        </span>
      </div>
    </Doing>
  );
}

export const newKey = (server: string, service?: Owner): Promise<boolean> =>
  openThen<Made>(
    (close) => <NewKeyForm server={server} service={service} close={close} />,
    showToken,
  );
