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

/** Chọn một giá trị trong response của request khác. Trả về cả `{{$response(…)}}`. */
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
      toastError(t('Chưa gửi được'), error);
    } finally {
      setBusy(false);
    }
  };
  const now = loaded?.id === request ? loaded : null;
  return (
    <Dialog
      title={t('Lấy từ response của request khác')}
      size="md"
      submitLabel={t('Chèn')}
      submitDisabled={!text}
      onClose={() => close()}
      onSubmit={() => text && close(text)}
    >
      <div className={styles.form}>
        <SearchSelect
          label={t('Request')}
          search={t('Tìm request')}
          nothing={t('Không có request này')}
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
              t('Chọn một request')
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
                {now.sample ? t('Gửi lại') : t('Gửi request này')}
              </Button>
            }
          />
        )}
        <TextField
          label={t('Lấy phần nào')}
          value={path}
          onChange={setPath}
          mono
          placeholder="$.data.token"
          hint={t('Bấm vào một giá trị ở trên, hoặc gõ JSONPath. Để trống là lấy cả body.')}
        />
        <div className={styles.field}>
          <span>{t('Khi chưa có response')}</span>
          <Select
            label={t('Khi chưa có response')}
            value={resend}
            options={[
              { value: '', label: t('Báo lỗi, không tự gửi') },
              { value: 'auto', label: t('Tự gửi request đó') },
              { value: '15m', label: t('Tự gửi, và gửi lại khi đã quá 15 phút') },
              { value: '1h', label: t('Tự gửi, và gửi lại khi đã quá 1 giờ') },
              { value: 'always', label: t('Lần nào cũng gửi lại') },
            ]}
            onChange={setResend}
          />
        </div>
        {node && !text && (
          <p className={styles.problem}>
            {t('Đường dẫn có dấu ngoặc nhọn nên không viết được trong {{ }}.')}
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
        {problem ?? t('Request này chưa có response nào.')} {action}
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
              ? t('Body quá lớn để hiện ở đây. Hãy gõ đường dẫn.')
              : t('Body không phải JSON. Lấy được cả body, hoặc một header.')}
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

/** Collection đang làm đứng trước. Request đang mở không có trong danh sách, vì lấy của chính nó là vòng lặp. */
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
