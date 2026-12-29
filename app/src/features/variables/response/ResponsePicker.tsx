import { useCallback, useEffect, useMemo, useState } from 'react';
import { errorMessage } from '@/engine/client';
import { responseRef } from '@/features/parts/responseRef';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { openDoc } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { everythingIn, nodeOf, pathTo, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Badge, MethodLabel, statusTone } from '@/ui/Labels';
import { type OptionGroup, SearchSelect } from '@/ui/SearchSelect';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { JsonPicker } from './JsonPicker';
import styles from './ResponsePicker.module.css';
import { type Sample, sampleOf } from './sample';

/** Picks a value from another request's response. Returns the whole `{{$response(…)}}`. */
export const pickResponse = async (): Promise<string | null> =>
  (await openDialog<string>((close) => <ResponsePicker close={close} />)) ?? null;

type Loaded = { id: string; sample: Sample | null; problem: string | null };

function ResponsePicker({ close }: { close: (text?: string) => void }) {
  const { collections, nodes } = useTree();
  const groups = useMemo(() => groupsOf(collections), [collections]);
  const [request, setRequest] = useState('');
  const [path, setPath] = useState('');
  const [resend, setResend] = useState('');
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [busy, setBusy] = useState(false);
  const node = nodes[request];
  const text = node ? responseRef(node, path.trim(), resend) : null;

  const load = useCallback(async (id: string) => {
    try {
      const sample = await sampleOf(id);
      setLoaded({ id, sample, problem: null });
    } catch (error) {
      setLoaded({ id, sample: null, problem: errorMessage(error) });
    }
  }, []);
  useEffect(() => {
    if (request) void load(request);
  }, [request, load]);

  const send = async () => {
    setBusy(true);
    try {
      await openDoc(request);
      await sendRequest(request);
      await load(request);
    } catch (error) {
      toastError(t("Couldn't send"), error);
    } finally {
      setBusy(false);
    }
  };
  const now = loaded?.id === request ? loaded : null;
  return (
    <Dialog
      title={t("Take from another request's response")}
      size="md"
      submitLabel={t('Insert')}
      submitDisabled={!text}
      onClose={() => close()}
      onSubmit={() => text && close(text)}
    >
      <div className={styles.form}>
        <SearchSelect
          label={t('Request')}
          search={t('Find a request')}
          nothing={t('No such request')}
          value={request}
          groups={groups}
          onChange={(id) => {
            setRequest(id);
            setPath('');
          }}
          display={
            node ? (
              <>
                <MethodLabel method={node.method ?? ''} short /> <ItemName name={node.name} />
              </>
            ) : (
              t('Choose a request')
            )
          }
        />
        {now && (
          <SampleView
            {...now}
            path={path}
            onPick={setPath}
            action={
              <Button size="sm" busy={busy} onClick={() => void send()}>
                {now.sample ? t('Send again') : t('Send this request')}
              </Button>
            }
          />
        )}
        <TextField
          label={t('Which part')}
          value={path}
          onChange={setPath}
          mono
          placeholder="$.data.token"
          hint={t('Click a value above, or type a JSONPath. Leave empty for the whole body.')}
        />
        <div className={styles.field}>
          <span>{t('When there is no response yet')}</span>
          <Select
            label={t('When there is no response yet')}
            value={resend}
            options={[
              { value: '', label: t('Report an error, never send it') },
              { value: 'auto', label: t('Send that request') },
              { value: '15m', label: t('Send it, and resend after 15 minutes') },
              { value: '1h', label: t('Send it, and resend after 1 hour') },
              { value: 'always', label: t('Resend every time') },
            ]}
            onChange={setResend}
          />
        </div>
        {node && !text && (
          <p className={styles.problem}>
            {t('The path contains braces, so it cannot be written inside {{ }}.')}
          </p>
        )}
      </div>
    </Dialog>
  );
}

interface SampleProps extends Loaded {
  path: string;
  onPick: (path: string) => void;
  action: React.ReactNode;
}

function SampleView({ sample, problem, path, onPick, action }: SampleProps) {
  const response = sample?.report.response;
  if (!sample || !response) {
    return (
      <div className={styles.nothing}>
        {problem ?? t('This request has no response yet.')} {action}
      </div>
    );
  }
  const { json, isTooLarge, report } = sample;
  return (
    <div className={styles.sample}>
      <div className={styles.status}>
        <Badge tone={statusTone(response.status)}>
          {response.status} {response.reason}
        </Badge>
        <span>{formatAgo(report.at)}</span>
        {action}
      </div>
      <div className={styles.values}>
        {json === undefined ? (
          <p className={styles.nothing}>
            {isTooLarge
              ? t('The body is too large to show here. Type the path instead.')
              : t('The body is not JSON. You can take the whole body or a header.')}
          </p>
        ) : (
          <ul className={styles.tree} aria-label={t('Body')}>
            <JsonPicker value={json} path={[]} chosen={path} onPick={onPick} />
          </ul>
        )}
        <h3 className={styles.title}>{t('Headers')}</h3>
        <ul className={styles.tree}>
          {response.headers.map(({ name, value }, index) => {
            const own = `header:${name}`;
            return (
              <li key={index}>
                <button
                  type="button"
                  className={styles.pick}
                  aria-pressed={path === own}
                  onClick={() => onPick(own)}
                >
                  <span className={styles.key}>{name}</span>
                  <span className={styles.value}>{value}</span>
                </button>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}

/** The working collection comes first. The open request is not listed, since taking from itself is a loop. */
function groupsOf(collections: string[]): OptionGroup<string>[] {
  const active = activeItem();
  const [here] = active ? pathTo(active) : [];
  return collections
    .toSorted((a, b) => Number(b === here?.id) - Number(a === here?.id))
    .map((id) => ({
      label: namedOr(nodeOf(id)?.name),
      options: everythingIn(id)
        .filter((node) => node.kind === 'request' && node.id !== active)
        .map((node) => ({
          value: node.id,
          label: pathTo(node.id)
            .slice(1)
            .map(({ name }) => namedOr(name))
            .join(' / '),
          keywords: `${node.method} ${node.url}`,
        })),
    }))
    .filter(({ options }) => options.length > 0);
}
