import { ChevronDown, FileDown, History, Play, RotateCw, Square, Terminal } from 'lucide-react';
import { useEffect } from 'react';
import { momentOf, useToday } from '@/features/parts/days';
import { formatNumber, t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { aimAt, resultList } from './aim';
import { exportMenu } from './files';
import { badRows } from './result/look';
import { type Loaded, readList, useRuns } from './runs';
import { openCommand } from './setup/CommandDialog';
import { candidatesIn, planOf } from './setup/plan';
import { SavedRuns } from './setup/SavedRuns';
import { canRunAgain, environmentOf, runAgain, runNow, runTab, stopRun } from './start';
import { changeTab, openSetup, type RunState } from './tab';
import { badOf, stateWords } from './words';

/**
 * Drops the second click of a double click: it lands on the button that just appeared in the same place and
 * would run again.
 */
const once =
  (work: () => unknown) =>
  ({ detail }: { detail: number }) => {
    if (detail < 2) void work();
  };

/** A button on the collection and folder pages. */
export function RunButton({ id }: { id: string }) {
  const keys = useShortcut('run.open');
  return (
    <Button
      size="sm"
      icon={Play}
      shortcut={keys}
      onClick={(event) => {
        if (event.altKey) once(() => runNow([id]))(event);
        else openSetup([id]);
      }}
    >
      {t('Run')}
    </Button>
  );
}

/** The page header buttons while configuring a run. */
export function SetupTools({ id, state }: { id: string; state: RunState }) {
  const { targets, config } = state;
  const nodes = useTree((tree) => tree.nodes);
  const skipped = new Set(config.skip);
  const count = planOf(candidatesIn(targets, nodes), config).filter(
    ({ node }) => !skipped.has(node.id),
  ).length;
  const keys = useShortcut('run.open');
  return (
    <>
      <SavedRuns tab={id} />
      <Button size="sm" icon={Terminal} onClick={() => openCommand(state)}>
        {t('Command for CI')}
      </Button>
      <Button
        variant="primary"
        size="sm"
        icon={Play}
        disabled={!count}
        shortcut={keys}
        onClick={once(() => runTab(id))}
      >
        {t('Run {count} {count:request|requests}', { count: formatNumber(count) })}
      </Button>
    </>
  );
}

/** The page header buttons while viewing a run. */
export function ResultTools({ id, loaded }: { id: string; loaded: Loaded }) {
  const { entry } = loaded;
  const again = useShortcut('run.again');
  const bad = badOf(entry.counts);
  if (entry.state === 'running') {
    return (
      <Button
        size="sm"
        icon={Square}
        onClick={() => {
          // Stopping removes this button, taking the keyboard focus with it.
          aimAt(resultList(entry.id));
          void stopRun(entry.id);
        }}
      >
        {t('Stop')}
      </Button>
    );
  }
  const can = canRunAgain(loaded);
  return (
    <>
      <OtherRuns id={id} loaded={loaded} />
      <Menu align="end" items={exportMenu(entry)}>
        <Button size="sm" icon={FileDown}>
          {t('Export')}
        </Button>
      </Menu>
      {can && bad > 0 && (
        <Button
          size="sm"
          icon={RotateCw}
          onClick={once(() => runAgain(id, loaded, badRows(loaded)))}
        >
          {t('Rerun {count} failed', { count: formatNumber(bad) })}
        </Button>
      )}
      {can && (
        <Button
          variant="primary"
          size="sm"
          icon={RotateCw}
          shortcut={again}
          title={sameEnvironment(loaded)}
          onClick={once(() => runAgain(id, loaded))}
        >
          {t('Rerun')}
        </Button>
      )}
    </>
  );
}

/** Says up front that running again still uses the old environment, when the app has moved to another. */
function sameEnvironment({ entry, setup }: Loaded): string | undefined {
  if (environmentOf(setup.config) === entry.environment) return undefined;
  return entry.environment
    ? t('Still uses the {name} environment, like this run', { name: entry.environmentName })
    : t('Still uses no environment, like this run');
}

const MOST = 12;

/** Quickly switch to another run of the same things. */
function OtherRuns({ id, loaded: { entry } }: { id: string; loaded: Loaded }) {
  const list = useRuns((runs) => runs.list);
  const today = useToday();
  useEffect(() => {
    if (!list) void readList().catch(() => {});
  }, [list]);
  const key = entry.targets.toSorted().join();
  const same = (list ?? []).filter(({ targets }) => targets.toSorted().join() === key);
  const items = (): MenuEntry[] => [
    ...same.slice(0, MOST).map((one) => {
      const { label, icon } = stateWords(one);
      return {
        label: momentOf(one.at, today),
        icon,
        hint: label,
        checked: one.id === entry.id,
        onSelect: () => changeTab(id, { shown: one.id, view: 'result' }),
      };
    }),
    '-',
    { label: t('All runs'), icon: History, onSelect: () => runCommand('run.list') },
  ];
  if (same.length < 2) {
    return (
      <IconButton
        label={t('All runs')}
        icon={History}
        size="sm"
        onClick={() => runCommand('run.list')}
      />
    );
  }
  return (
    <Menu align="end" items={items}>
      <Button size="sm" icon={History}>
        {t('Runs')}
        <ChevronDown size={12} aria-hidden />
      </Button>
    </Menu>
  );
}
