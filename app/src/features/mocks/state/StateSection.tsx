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

/** The mock's `pm.state`: view, edit, delete. */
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
            {t('Try again')}
          </Button>
        }
      >
        {problem}
      </Banner>
    );
  }
  if (!value) {
    return isSlow ? <p className={styles.none}>{t('Reading state…')}</p> : null;
  }
  const isPast = run !== undefined;
  const isEmpty = !Object.keys(value.values).length;

  const set = (key: string, next: JsonValue | undefined) =>
    attempt(t("Couldn't change the state"), () =>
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
    // Undo could only restore the shown text, and that text has masked the real value.
    if (isMasked(old)) {
      const sure = await confirm({
        title: t('Delete key {key}?', { key }),
        message: t("Part of this value is hidden, so deleting it can't be undone."),
        confirmLabel: t('Delete key'),
        danger: true,
      });
      if (sure) await set(key, undefined);
      return;
    }
    await set(key, undefined);
    undoable(t('Deleted key {key}', { key }), () => set(key, old));
  };
  const clear = async (andLog: boolean) => {
    const sure = await confirm({
      title: andLog ? t('Clear both log and state?') : t('Clear state?'),
      message: andLog
        ? t('The state of every session and the log of the run shown are gone permanently.')
        : t(
            'The state of every session is gone permanently. The mock starts over with its initial data.',
          ),
      confirmLabel: andLog ? t('Clear both') : t('Clear state'),
      danger: true,
    });
    if (!sure) return;
    await attempt(t("Couldn't delete it"), async () => {
      await call('mock.clearState', { mock: id });
      if (!andLog) return;
      // The run the Log section shows: selected, running, or latest.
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
              {t('Show current state')}
            </Button>
          }
        >
          {t('This is the state when a past run ended, read only.')}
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
              {t('Clear state')}
            </Button>
            <Button size="sm" icon={Eraser} onClick={() => void clear(true)}>
              {t('Clear log and state')}
            </Button>
          </>
        )}
      </div>
      {isEmpty ? (
        <EmptyState icon={Database} title={t('No state yet')}>
          {isPast
            ? t('That run kept no data.')
            : t('Data your code writes with pm.state.set shows here and stays for the next run.')}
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

/** Only ask which session when there is more than the shared one. */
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
    return doc.sessions ? <span className={styles.hint}>{t('No session yet')}</span> : null;
  }
  return (
    <Select
      size="sm"
      label={t('Session')}
      value={value.session}
      options={value.sessions.map((one) => ({
        value: one,
        label: one ? t('Session {name}', { name: one }) : t('Shared session'),
      }))}
      onChange={onChange}
    />
  );
}
