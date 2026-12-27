import { Database, Eraser, Pencil, Trash2 } from 'lucide-react';
import type { JsonValue, MockDoc, MockStateView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { Button, IconButton } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { ValueTree } from '@/ui/ValueTree';
import { showState, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import { editValue } from './EditValue';
import styles from './State.module.css';

/** `pm.state` của mock: xem, sửa, xóa. */
export function StateSection({ id, doc }: { id: string; doc: MockDoc }) {
  const run = useMocks(({ stateRuns }) => stateRuns[id]);
  const running = useRunningMock(id);
  const version = useVersion('mockStateChanged', 'mocksChanged', 'resync');
  const [wanted, setWanted] = useMemory<Record<string, string>>('mock session', NONE);
  const session = wanted[id];
  const { value, problem } = useRefreshed(`${id} ${run} ${session} ${version}`, () =>
    call('mock.states', {
      mock: id,
      ...(session === undefined ? {} : { session }),
      ...(run === undefined ? {} : { run }),
    }),
  );
  if (problem) return <Banner kind="error">{problem}</Banner>;
  if (!value) return null;
  const isPast = run !== undefined;
  const entries = Object.entries(value.values).sort(([a], [b]) => a.localeCompare(b));

  const set = (key: string, next: JsonValue | undefined) =>
    attempt(t('Chưa sửa được state'), () =>
      call('mock.setState', {
        mock: id,
        session: value.session,
        key,
        ...(next === undefined ? {} : { value: next }),
      }),
    );
  const edit = async (key: string, old: JsonValue) => {
    const next = await editValue(key, old);
    if (next !== undefined) await set(key, next.value);
  };
  const remove = async (key: string, old: JsonValue) => {
    await set(key, undefined);
    undoable(t('Đã xóa khóa {key}', { key }), () => set(key, old));
  };
  const clear = async (andLog: boolean) => {
    const sure = await confirm({
      title: andLog ? t('Xóa cả log và state?') : t('Xóa state?'),
      message: andLog
        ? t('State của mọi phiên và log của lần chạy đang xem mất hẳn.')
        : t('State của mọi phiên mất hẳn. Mock bắt đầu lại với dữ liệu đầu.'),
      confirmLabel: andLog ? t('Xóa cả hai') : t('Xóa state'),
      danger: true,
    });
    if (!sure) return;
    await attempt(t('Chưa xóa được'), async () => {
      await call('mock.clearState', { mock: id });
      if (!andLog) return;
      // Lần chạy mà mục Log đang hiện: đang chọn, đang chạy, hoặc gần nhất.
      const chosen = useMocks.getState().looking[id]?.run ?? running?.run;
      const shown = chosen ?? (await call('mock.runs', { mock: id }))[0]?.id;
      if (shown !== undefined) await call('mock.clear', { run: shown });
    });
  };

  return (
    <div className={styles.state}>
      {isPast && (
        <Banner
          kind="info"
          actions={
            <Button size="sm" onClick={() => showState(id, null)}>
              {t('Xem state hiện tại')}
            </Button>
          }
        >
          {t('Đây là state lúc một lần chạy đã qua kết thúc, chỉ để xem.')}
        </Banner>
      )}
      <div className={styles.bar}>
        <Sessions
          doc={doc}
          value={value}
          onChange={(next) => setWanted({ ...wanted, [id]: next })}
        />
        <span className={styles.gap} />
        {!isPast && value.sessions.length > 0 && (
          <>
            <Button size="sm" icon={Trash2} onClick={() => void clear(false)}>
              {t('Xóa state')}
            </Button>
            <Button size="sm" icon={Eraser} onClick={() => void clear(true)}>
              {t('Xóa cả log và state')}
            </Button>
          </>
        )}
      </div>
      {!entries.length ? (
        <EmptyState icon={Database} title={t('Chưa có state')}>
          {isPast
            ? t('Lần chạy đó không giữ lại dữ liệu nào.')
            : t('Code ghi bằng pm.state.set thì dữ liệu hiện ở đây, và còn lại cho lần chạy sau.')}
        </EmptyState>
      ) : (
        <table className={styles.table} aria-label={t('State của mock')}>
          <tbody>
            {entries.map(([key, one]) => (
              <tr key={key}>
                <th scope="row" className="mono selectable">
                  {key}
                </th>
                <td className="mono selectable">
                  <ValueTree value={one as JsonValue} />
                </td>
                <td className={styles.actions}>
                  {!isPast && (
                    <>
                      <IconButton
                        label={t('Sửa {key}', { key })}
                        icon={Pencil}
                        size="sm"
                        onClick={() => void edit(key, one as JsonValue)}
                      />
                      <IconButton
                        label={t('Xóa khóa {key}', { key })}
                        icon={Trash2}
                        size="sm"
                        onClick={() => void remove(key, one as JsonValue)}
                      />
                    </>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

const NONE: Record<string, string> = {};

/** Chỉ hỏi phiên nào khi có hơn phiên chung. */
function Sessions({
  doc,
  value,
  onChange,
}: {
  doc: MockDoc;
  value: MockStateView;
  onChange: (session: string) => void;
}) {
  const several = value.sessions.length > 1 || value.sessions.some(Boolean);
  if (!several) {
    return doc.sessions ? <span className={styles.hint}>{t('Chưa có phiên nào')}</span> : null;
  }
  return (
    <Select
      size="sm"
      label={t('Phiên')}
      value={value.session}
      options={value.sessions.map((one) => ({
        value: one,
        label: one ? t('Phiên {name}', { name: one }) : t('Phiên chung'),
      }))}
      onChange={onChange}
    />
  );
}
