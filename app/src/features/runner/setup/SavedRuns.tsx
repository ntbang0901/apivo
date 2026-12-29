import { Bookmark, FilePlus2, PencilLine, RotateCcw, Save, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
import type { RunConfig } from '@/engine/api';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { amendItem, openDoc, useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { nodeOf, pathTo } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { toast } from '@/ui/toast';
import { blankConfig } from '../config';
import { changeTab, type RunState, useRunTab } from '../tab';

/** The collection holding everything chosen. `null` when they are in several. */
function homeOf(targets: string[]): string | null {
  const roots = new Set(targets.flatMap((id) => pathTo(id)[0]?.id ?? []));
  const [only] = roots;
  return roots.size === 1 && nodeOf(only)?.kind === 'collection' ? (only ?? null) : null;
}

const change = (home: string, work: (runs: RunConfig[]) => RunConfig[]) =>
  attempt(t("Couldn't save the run configuration"), async () => {
    await amendItem<'collection'>(home, (doc) => ({ ...doc, runs: work(doc.runs) }));
    return true;
  });

/** The configuration as stored in a collection, including what is chosen to run. */
const kept = ({ targets, config }: RunState, home: string, name: string): RunConfig => ({
  ...config,
  name,
  items: targets.length === 1 && targets[0] === home ? [] : targets,
});

/** The collection's named runs, reusable by the team and the command line. */
export function SavedRuns({ tab }: { tab: string }) {
  const state = useRunTab(tab);
  const home = homeOf(state.targets);
  return home ? <Choices key={home} tab={tab} home={home} state={state} /> : null;
}

function Choices({ tab, home, state }: { tab: string; home: string; state: RunState }) {
  const { config } = state;
  useEffect(() => void openDoc(home), [home]);
  const runs = useDoc<'collection'>(home)?.runs ?? [];
  const own = runs.find(({ name }) => name === config.name);
  const isChanged = own !== undefined && !equal(own, kept(state, home, own.name));
  const use = (run: RunConfig) =>
    changeTab(tab, { config: run, targets: run.items.length ? run.items : [home] });
  const named = (name: string) => changeTab(tab, { config: { ...state.config, name } });

  const saveNew = async () => {
    const name = await ask({
      title: t('Save run configuration'),
      label: t('Name'),
      placeholder: t('Example: Smoke test'),
      submitLabel: t('Save'),
      check: (name) =>
        runs.some((run) => run.name === name.trim()) ? t('This name is taken') : null,
    });
    if (!name) return;
    if (!(await change(home, (list) => [...list, kept(state, home, name)]))) return;
    named(name);
    toast(t('Saved “{name}” in the collection', { name }), {
      kind: 'ok',
      description: t('The command line runs it with --run "{name}".', { name }),
    });
  };
  const update = async (name: string) => {
    const next = kept(state, home, name);
    const done = await change(home, (list) => list.map((run) => (run.name === name ? next : run)));
    if (done) toast(t('Saved “{name}” in the collection', { name }), { kind: 'ok' });
  };
  const rename = async (old: string) => {
    const name = await ask({
      title: t('Rename run configuration'),
      label: t('Name'),
      initial: old,
      check: (name) =>
        name.trim() !== old && runs.some((run) => run.name === name.trim())
          ? t('This name is taken')
          : null,
    });
    if (!name || name === old) return;
    const done = await change(home, (list) =>
      list.map((run) => (run.name === old ? { ...run, name } : run)),
    );
    if (done) named(name);
  };
  const remove = async (removed: RunConfig) => {
    const { name } = removed;
    const at = runs.indexOf(removed);
    if (!(await change(home, (list) => list.filter((run) => run.name !== name)))) return;
    named('');
    undoable(t('Deleted “{name}”', { name }), async () => {
      const done = await change(home, (list) =>
        list.some((run) => run.name === name) ? list : list.toSpliced(at, 0, removed),
      );
      if (done) named(name);
    });
  };

  const items = (): MenuEntry[] => [
    ...(runs.length
      ? [
          { heading: t('Saved configurations') },
          ...runs.map((run) => ({
            label: run.name,
            checked: run.name === own?.name,
            onSelect: () => use(run),
          })),
          '-' as const,
        ]
      : []),
    isChanged && {
      label: t('Save changes to “{name}”', { name: own.name }),
      icon: Save,
      onSelect: () => void update(own.name),
    },
    { label: t('Save as new…'), icon: FilePlus2, onSelect: () => void saveNew() },
    own && { label: t('Rename…'), icon: PencilLine, onSelect: () => void rename(own.name) },
    {
      label: t('Back to defaults'),
      icon: RotateCcw,
      onSelect: () => changeTab(tab, { config: blankConfig() }),
    },
    own && '-',
    own && {
      label: t('Delete “{name}”', { name: own.name }),
      icon: Trash2,
      danger: true,
      onSelect: () => void remove(own),
    },
  ];
  return (
    <Menu align="end" items={items}>
      <Button size="sm" icon={Bookmark}>
        {own ? own.name : t('Saved configurations')}
        {isChanged && ` · ${t('edited')}`}
      </Button>
    </Menu>
  );
}
