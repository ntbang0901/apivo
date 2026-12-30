import { Download } from 'lucide-react';
import { useMemo } from 'react';
import type { AuditFilter } from '@/engine/api';
import { call } from '@/engine/client';
import { useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useHeld } from '@/state/held';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Skeleton } from '@/ui/Skeleton';
import { toast, toastError } from '@/ui/toast';
import { AuditLines } from './AuditLines';
import { useLog } from './auditLog';
import { ACTS, actName } from './auditWords';
import { DateField, Heading, Nothing } from './Parts';
import { useRemote } from './remote';
import styles from './server.module.css';
import { dayOf } from './words';

/** The start of the day typed in a date field, in this machine's time. */
const startOf = (day: string, plus = 0) => {
  if (!day) return undefined;
  const date = new Date(`${day}T00:00:00`);
  date.setDate(date.getDate() + plus);
  return date.getTime();
};

type Range = 'any' | 'today' | 'week' | 'month' | 'custom';

export function Audit({ server }: { server: string }) {
  const [actor, setActor] = useHeld('audit actor', '');
  const [chosenAct, setAct] = useHeld('audit act', '');
  const [range, setRange] = useHeld<Range>('audit range', 'any');
  const [from, setFrom] = useHeld('audit from', '');
  const [to, setTo] = useHeld('audit to', '');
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
          : startOf(dayOf(now), -days[range]),
    to: range === 'custom' ? startOf(to, 1) : undefined,
  };
  const { log, isStale, problem, busy, again, more } = useLog(server, filter);
  const members = useRemote(`${server}/members`, () => call('remote.members', { server }));
  const services = useRemote(`${server}/services`, () => call('remote.services', { server }));
  const workspaces = useRemote(`${server}/workspaces`, () => call('remote.workspaces', { server }));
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
  // Lines are told with these names, so they wait for them rather than change under the reader's eyes.
  const told = [members, services, workspaces];
  const isTold = told.every((one) => one.data !== undefined || one.problem);
  const refresh = () => {
    void again();
    // The server may have been away when they were asked for.
    for (const one of told) void one.reload();
  };
  const isFiltered = actor !== '' || chosenAct !== '' || range !== 'any';
  const clear = () => {
    setActor('');
    setAct('');
    setRange('any');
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
        <Button size="sm" busy={busy} onClick={refresh}>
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
              setFrom((old) => old || dayOf(now));
              setTo((old) => old || dayOf(now));
            }
            setRange(next);
          }}
        />
        {range === 'custom' && (
          <>
            <DateField
              label={t('From§date')}
              value={from}
              max={to || dayOf(now)}
              onChange={setFrom}
            />
            <DateField
              label={t('To§date')}
              value={to}
              min={from || undefined}
              max={dayOf(now)}
              onChange={setTo}
            />
          </>
        )}
      </div>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" busy={busy} onClick={refresh}>
              {t('Try again')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
      {!log || !isTold ? (
        !problem && <Skeleton />
      ) : log.lines.length === 0 ? (
        <Nothing clear={isFiltered && clear}>
          {isFiltered ? t('Nothing in the log matches.') : t('The log is empty.')}
        </Nothing>
      ) : (
        <AuditLines key={log.key} lines={log.lines} names={names} isStale={isStale} more={more} />
      )}
    </>
  );
}
