import { Download } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AuditFilter, AuditLine } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Skeleton } from '@/ui/Skeleton';
import { toast, toastError } from '@/ui/toast';
import { AuditLines } from './AuditLines';
import { ACTS, actName } from './auditWords';
import { Heading } from './Parts';
import { useRemote } from './remote';
import styles from './server.module.css';

/** Pages of the log, newest first, growing as the reader scrolls. */
function useLog(server: string, filter: AuditFilter) {
  const key = JSON.stringify(filter);
  const [lines, setLines] = useState<AuditLine[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const turn = useRef(0);
  const read = async (before?: number) => {
    const mine = before === undefined ? ++turn.current : turn.current;
    setBusy(true);
    setProblem(null);
    try {
      const page = await call('remote.audit', { server, filter: JSON.parse(key), before });
      if (mine !== turn.current) return;
      setLines((old) => (before === undefined ? page.lines : [...(old ?? []), ...page.lines]));
      setNext(page.next);
    } catch (error) {
      if (mine === turn.current) setProblem(errorMessage(error));
    }
    if (mine === turn.current) setBusy(false);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new filter reads from the top
  useEffect(() => {
    setLines(null);
    setNext(null);
    void read();
    return () => {
      turn.current++;
    };
  }, [server, key]);
  return {
    lines,
    problem,
    busy,
    again: () => void read(),
    more: next !== null && !busy ? () => void read(next) : null,
  };
}

/** The start of the day typed in a date field, in this machine's time. */
const startOf = (day: string, plus = 0) => {
  if (!day) return undefined;
  const date = new Date(`${day}T00:00:00`);
  date.setDate(date.getDate() + plus);
  return date.getTime();
};

type Range = 'any' | 'today' | 'week' | 'month' | 'custom';

/** Today in this machine's time, as a date field writes it. */
const today = (now: number) => new Date(now).toLocaleDateString('en-CA');

export function Audit({ server }: { server: string }) {
  const [actor, setActor] = useState('');
  const [chosenAct, setAct] = useState('');
  const [range, setRange] = useState<Range>('any');
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const now = useToday();
  const days = { today: 0, week: 6, month: 29 };
  const filter: AuditFilter = {
    actor: actor || undefined,
    act: chosenAct || undefined,
    from:
      range === 'any'
        ? undefined
        : range === 'custom'
          ? startOf(from)
          : startOf(today(now), -days[range]),
    to: range === 'custom' ? startOf(to, 1) : undefined,
  };
  const log = useLog(server, filter);
  const members = useRemote(server, () => call('remote.members', { server }));
  const services = useRemote(server, () => call('remote.services', { server }));
  const workspaces = useRemote(server, () => call('remote.workspaces', { server }));
  const actors = [...(members.data?.people ?? []), ...(services.data ?? [])];
  const names = useMemo(
    () =>
      new Map([
        ...(members.data?.people ?? []).map((one) => [one.id, one.name] as const),
        ...(services.data ?? []).map((one) => [one.id, one.name] as const),
        ...(workspaces.data ?? []).map((one) => [one.id, one.name ?? one.id] as const),
      ]),
    [members.data, services.data, workspaces.data],
  );
  const again = () => {
    log.again();
    // Lines are told with these names; the server may have been away when they were asked for.
    for (const one of [members, services, workspaces]) one.reload();
  };
  const save = async (format: 'csv' | 'json') => {
    const path = await platform.pickSavePath({
      title: t('Export the audit log'),
      name: `audit.${format}`,
    });
    if (!path) return;
    try {
      const { rows } = await call('remote.exportAudit', { server, filter, path, format });
      toast(t('Exported {count} {count:row|rows}', { count: rows }), {
        kind: 'ok',
        description: path,
      });
    } catch (error) {
      toastError(t("Couldn't export"), error);
    }
  };
  return (
    <>
      <Heading title={t('Audit log')}>
        <Button size="sm" busy={log.busy} onClick={again}>
          {t('Refresh')}
        </Button>
        <Menu
          align="end"
          items={[
            { label: t('Export as CSV…'), onSelect: () => void save('csv') },
            { label: t('Export as JSON…'), onSelect: () => void save('json') },
          ]}
        >
          <Button size="sm" icon={Download}>
            {t('Export')}
          </Button>
        </Menu>
      </Heading>
      <div className={styles.filters}>
        <Select
          size="sm"
          label={t('Person')}
          value={actor}
          options={[
            { value: '', label: t('Everyone') },
            ...actors.map((one) => ({ value: one.id, label: one.name })),
          ]}
          onChange={setActor}
        />
        <Select
          size="sm"
          label={t('Action§audit')}
          value={chosenAct}
          options={[
            { value: '', label: t('Every action') },
            ...ACTS.map((value) => ({ value, label: actName(value) })),
          ]}
          onChange={setAct}
        />
        <Select<Range>
          size="sm"
          label={t('Time§range')}
          value={range}
          options={[
            { value: 'any', label: t('Any time') },
            { value: 'today', label: t('Today') },
            { value: 'week', label: t('Last 7 days') },
            { value: 'month', label: t('Last 30 days') },
            { value: 'custom', label: t('Between two dates…') },
          ]}
          onChange={(next) => {
            // A date field with nothing in it shows today anyway, so start from what it shows.
            if (next === 'custom') {
              setFrom((old) => old || today(now));
              setTo((old) => old || today(now));
            }
            setRange(next);
          }}
        />
        {range === 'custom' && (
          <>
            <label className={styles.actions}>
              <span className={styles.dim}>{t('From§date')}</span>
              <input
                type="date"
                className={styles.date}
                value={from}
                onChange={(event) => setFrom(event.target.value)}
              />
            </label>
            <label className={styles.actions}>
              <span className={styles.dim}>{t('To§date')}</span>
              <input
                type="date"
                className={styles.date}
                value={to}
                onChange={(event) => setTo(event.target.value)}
              />
            </label>
          </>
        )}
      </div>
      {log.problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={again}>
              {t('Try again')}
            </Button>
          }
        >
          {log.problem}
        </Banner>
      )}
      {log.lines === null ? (
        !log.problem && <Skeleton />
      ) : log.lines.length === 0 ? (
        <p className={styles.dim}>{t('Nothing in the log matches.')}</p>
      ) : (
        <AuditLines lines={log.lines} names={names} more={log.more} />
      )}
    </>
  );
}
