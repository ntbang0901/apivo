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
  { label: t('Dataset từ file…'), icon: FilePlus2, onSelect: () => void newFromFile() },
  { label: t('Dữ liệu mẫu: 100 khách'), icon: Sparkles, onSelect: () => void useSample() },
  { label: t('Sinh dữ liệu…'), icon: Wand2, onSelect: () => void openGenerate(null) },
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
  // Nội dung dataset đổi là phiên bản của nó trong cây đổi.
  const known = useTree((state) =>
    state.datasets.map((id) => `${id} ${state.nodes[id]?.revision}`).join(),
  );
  useEffect(() => {
    if (known) void readBroken();
  }, [known]);
  return (
    <SidebarFrame
      title={t('Dữ liệu')}
      actions={
        <Menu align="end" items={ways}>
          <IconButton label={t('Dataset mới')} icon={Plus} size="sm" />
        </Menu>
      }
    >
      {datasets.length === 0 ? (
        <EmptyState
          icon={Database}
          title={t('Chưa có dataset')}
          actions={
            <>
              <Button icon={FilePlus2} onClick={() => void newFromFile()}>
                {t('Chọn file…')}
              </Button>
              <Button icon={Sparkles} onClick={() => void useSample()}>
                {t('Dùng dữ liệu mẫu')}
              </Button>
              <Button icon={Wand2} onClick={() => void openGenerate(null)}>
                {t('Sinh dữ liệu…')}
              </Button>
            </>
          }
        >
          {t('Hỏi file CSV, JSON, Excel bằng SQL, rồi chạy collection với từng dòng.')}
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
    const name = await askName(t('Đổi tên dataset'), node.name, []);
    if (name) await rename(id, name);
  };
  const add = async () => {
    openDataset(id);
    await openDoc(id);
    if (docOf(id)) await addFile(id);
  };
  const menu = (): MenuEntry[] => [
    { label: t('Mở'), icon: Database, onSelect: () => openDataset(id) },
    !problem && { label: t('Thêm nguồn từ file…'), icon: FilePlus2, onSelect: () => void add() },
    { label: t('Sửa dạng YAML'), icon: FileCode, onSelect: () => void openYaml(id) },
    '-',
    !problem && { label: t('Đổi tên…'), icon: PencilLine, onSelect: () => void ask() },
    !problem && { label: t('Nhân bản'), icon: CopyPlus, onSelect: () => void duplicateItems([id]) },
    { label: t('Hiện file'), icon: FolderOpen, onSelect: () => void revealFile(id) },
    ...datasetMenu(node),
    '-',
    { label: t('Xóa'), icon: Trash2, danger: true, onSelect: () => void removeDataset(id) },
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
                ? t('Thu lại {name}', { name: nameOf(node) })
                : t('Mở ra {name}', { name: nameOf(node) })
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
              <TriangleAlert size={13} aria-label={t('Có nguồn hỏng')} className={styles.warn} />
            )}
          </button>
          <Menu align="end" items={menu}>
            <IconButton
              label={t('Việc khác với {name}', { name: nameOf(node) })}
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
          {!problem && !node.parts?.length && <li className={styles.none}>{t('Chưa có nguồn')}</li>}
        </ul>
      )}
    </li>
  );
}
