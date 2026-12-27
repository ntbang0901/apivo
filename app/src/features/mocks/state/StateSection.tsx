import { Database, Eraser, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { JsonValue, MockDoc, MockStateView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { showState, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import { editValue, isMasked } from './EditValue';
import styles from './State.module.css';
import { Values } from './Values';

/** `pm.state` của mock: xem, sửa, xóa. */
export function StateSection({ id, doc }: { id: string; doc: MockDoc }) {
  const run = useMocks(({ stateRuns }) => stateRuns[id]);
  const running = useRunningMock(id);
  const version = useVersion('mockStateChanged', 'mocksChanged', 'resync');
  const [wanted, setWanted] = useMemory<Record<string, string>>('mock session', NONE);
  const session = wanted[id];
  const [tries, setTry] = useState(0);
  const { value, problem, isSlow } = useRefreshed(
    `${id} ${run} ${session} ${version} ${tries}`,
    () =>
      call('mock.states', {
        mock: id,
        ...(session === undefined ? {} : { session }),
        ...(run === undefined ? {} : { run }),
      }),
  );
  if (problem) {
    return (
      <Banner
        kind="error"
        actions={
          <Button size="sm" onClick={() => setTry(tries + 1)}>
            {t('Thử lại')}
          </Button>
        }
      >
        {problem}
      </Banner>
    );
  }
  if (!value) {
    return isSlow ? <p className={styles.none}>{t('Đang đọc state…')}</p> : null;
  }
  const isPast = run !== undefined;
  const isEmpty = !Object.keys(value.values).length;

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
    // Hoàn tác chỉ trả lại được chữ đang hiện, mà chữ đó đã che mất giá trị thật.
    if (isMasked(old)) {
      const sure = await confirm({
        title: t('Xóa khóa {key}?', { key }),
        message: t('Giá trị này có chỗ đang che, nên xóa rồi thì không hoàn tác được.'),
        confirmLabel: t('Xóa khóa'),
        danger: true,
      });
      if (sure) await set(key, undefined);
      return;
    }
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
      {isEmpty ? (
        <EmptyState icon={Database} title={t('Chưa có state')}>
          {isPast
            ? t('Lần chạy đó không giữ lại dữ liệu nào.')
            : t('Code ghi bằng pm.state.set thì dữ liệu hiện ở đây, và còn lại cho lần chạy sau.')}
        </EmptyState>
      ) : (
        <Values
          key={`${run} ${value.session}`}
          values={value.values as Record<string, JsonValue>}
          {...(!isPast && { onEdit: edit, onRemove: remove })}
        />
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
