import {
  ChevronRight,
  CopyPlus,
  Database,
  FileCode,
  FilePlus2,
  FolderOpen,
  MoreHorizontal,
  PencilLine,
  Plus,
  Sparkles,
  Table2,
  Terminal,
  Trash2,
  TriangleAlert,
  Wand2,
} from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { datasetMenu } from '@/shell/registry';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { docOf, openDoc } from '@/state/docs';
import { useSidebarQuery } from '@/state/sidebarQuery';
import { useTabs } from '@/state/tabs';
import { nameOf, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { ContextMenu, Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { duplicateItems, rename, revealFile } from '../parts/items';
import { addFile, newFromFile, openDataset, useSample } from './actions';
import { askName } from './askName';
import styles from './DatasetsView.module.css';
import { readBroken } from './follow';
import { openGenerate } from './GenerateDialog';
import { removeDataset } from './parts';
import { useDatasets, usePicked } from './state';
import { openYaml } from './yaml';

const ways = (): MenuEntry[] => [
  { label: t('Dataset from a file…'), icon: FilePlus2, onSelect: () => void newFromFile() },
  { label: t('Sample data: 100 customers'), icon: Sparkles, onSelect: () => void useSample() },
  { label: t('Generate data…'), icon: Wand2, onSelect: () => void openGenerate(null) },
];

export const useDatasetMatches = (query: string): number =>
  useTree(
    ({ datasets, nodes }) =>
      datasets.filter((id) => score(query, nodes[id]?.name ?? '') > 0).length,
  );

export function DatasetsView() {
  const datasets = useTree((state) => state.datasets);
  const query = useSidebarQuery((state) => state.query);
  const nodes = useTree((state) => state.nodes);
  const shown = query ? datasets.filter((id) => score(query, nodes[id]?.name ?? '') > 0) : datasets;
  // A change of dataset content is a change of its version in the tree.
  const known = useTree((state) =>
    state.datasets.map((id) => `${id} ${state.nodes[id]?.revision}`).join(),
  );
  useEffect(() => {
    if (known) void readBroken();
  }, [known]);
  return (
    <SidebarFrame
      title={t('Data')}
      actions={
        <Menu align="end" items={ways}>
          <IconButton label={t('New dataset')} icon={Plus} size="sm" />
        </Menu>
      }
    >
      {datasets.length === 0 ? (
        <EmptyState
          icon={Database}
          title={t('No datasets yet')}
          actions={
            <>
              <Button icon={FilePlus2} onClick={() => void newFromFile()}>
                {t('Choose a file…')}
              </Button>
              <Button icon={Sparkles} onClick={() => void useSample()}>
                {t('Use sample data')}
              </Button>
              <Button icon={Wand2} onClick={() => void openGenerate(null)}>
                {t('Generate data…')}
              </Button>
            </>
          }
        >
          {t('Query CSV, JSON and Excel files with SQL, then run a collection once per row.')}
        </EmptyState>
      ) : (
        <ul className={styles.list}>
          {shown.map((id) => (
            <Row key={id} id={id} />
          ))}
        </ul>
      )}
    </SidebarFrame>
  );
}

function Row({ id }: { id: string }) {
  const node = useTree(({ nodes }) => nodes[id]);
  const unfolded = useDatasets((state) => state.unfolded[id] ?? false);
  const active = useTabs(({ active }) => active?.type === 'item' && active.id === id);
  const broken = useDatasets((state) =>
    Object.values(state.shapes[id] ?? {}).some(
      (shape) => shape.status !== 'ready' && shape.status !== 'notLoaded',
    ),
  );
  const picked = usePicked(id);
  const lost = useDatasets((state) => state.lost[id]);
  if (!node) return null;
  const problem = node.problem?.message;
  const toggle = () =>
    useDatasets.setState((state) => ({ unfolded: { ...state.unfolded, [id]: !unfolded } }));
  const ask = async () => {
    const name = await askName(t('Rename dataset'), node.name, []);
    if (name) await rename(id, name);
  };
  const add = async () => {
    openDataset(id);
    await openDoc(id);
    if (docOf(id)) await addFile(id);
  };
  const menu = (): MenuEntry[] => [
    { label: t('Open'), icon: Database, onSelect: () => openDataset(id) },
    !problem && {
      label: t('Add a source from a file…'),
      icon: FilePlus2,
      onSelect: () => void add(),
    },
    { label: t('Edit as YAML'), icon: FileCode, onSelect: () => void openYaml(id) },
    '-',
    !problem && { label: t('Rename…'), icon: PencilLine, onSelect: () => void ask() },
    !problem && {
      label: t('Duplicate'),
      icon: CopyPlus,
      onSelect: () => void duplicateItems([id]),
    },
    { label: t('Show file'), icon: FolderOpen, onSelect: () => void revealFile(id) },
    ...datasetMenu(node),
    '-',
    { label: t('Delete'), icon: Trash2, danger: true, onSelect: () => void removeDataset(id) },
  ];
  return (
    <li>
      <ContextMenu items={menu}>
        <div className={styles.row} data-active={active}>
          <button
            type="button"
            className={styles.fold}
            aria-label={
              unfolded
                ? t('Collapse {name}', { name: nameOf(node) })
                : t('Expand {name}', { name: nameOf(node) })
            }
            aria-expanded={unfolded}
            onClick={toggle}
          >
            <ChevronRight size={13} aria-hidden />
          </button>
          <button
            type="button"
            className={styles.name}
            title={problem ?? lost}
            onClick={() => openDataset(id)}
          >
            <Database size={14} aria-hidden />
            <span>
              <ItemName name={node.name} />
            </span>
            {(problem || broken || lost) && (
              <TriangleAlert
                size={13}
                aria-label={t('A source has a problem')}
                className={styles.warn}
              />
            )}
          </button>
          <Menu align="end" items={menu}>
            <IconButton
              label={t('More actions for {name}', { name: nameOf(node) })}
              icon={MoreHorizontal}
              size="sm"
              className={styles.more}
            />
          </Menu>
        </div>
      </ContextMenu>
      {unfolded && (
        <ul className={styles.parts}>
          {node.parts?.map((part) => (
            <li key={part.id}>
              <button
                type="button"
                aria-current={
                  active && picked !== null && picked.kind !== 'draft' && picked.id === part.id
                }
                onClick={() => openDataset(id, { kind: part.kind, id: part.id })}
              >
                {part.kind === 'source' ? (
                  <Table2 size={13} aria-hidden />
                ) : (
                  <Terminal size={13} aria-hidden />
                )}
                <span>{part.name}</span>
              </button>
            </li>
          ))}
          {!problem && !node.parts?.length && (
            <li className={styles.none}>{t('No sources yet')}</li>
          )}
        </ul>
      )}
    </li>
  );
}
