import {
  ChevronRight,
  Database,
  FilePlus2,
  MoreHorizontal,
  Plus,
  Sparkles,
  Table2,
  Terminal,
  TriangleAlert,
  Wand2,
} from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { openDoc, useDocs } from '@/state/docs';
import { useTabs } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu, Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { duplicateItems, removeItems, rename, revealFile } from '../parts/items';
import { newFromFile, openDataset, useSample } from './actions';
import { askName } from './askName';
import { addFile } from './DatasetEditor';
import styles from './DatasetsView.module.css';
import { readBroken } from './follow';
import { openGenerate } from './GenerateDialog';
import { useDatasets } from './state';
import { openYaml } from './yaml';

const ways = (): MenuEntry[] => [
  { label: t('Dataset từ file…'), icon: FilePlus2, onSelect: () => void newFromFile() },
  { label: t('Dữ liệu mẫu: 100 khách'), icon: Sparkles, onSelect: () => void useSample() },
  { label: t('Sinh dữ liệu…'), icon: Wand2, onSelect: () => void openGenerate(null) },
];

export function DatasetsView() {
  const datasets = useTree((state) => state.datasets);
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
          {datasets.map((id) => (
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
  const picked = useDatasets((state) => state.picked[id]);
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
    const doc = useDocs.getState().docs[id]?.doc;
    if (doc?.kind === 'dataset') await addFile(id, doc);
  };
  const menu = (): MenuEntry[] => [
    { label: t('Mở'), onSelect: () => openDataset(id) },
    !problem && { label: t('Thêm nguồn từ file…'), onSelect: () => void add() },
    { label: t('Sửa dạng YAML'), onSelect: () => void openYaml(id) },
    '-',
    !problem && { label: t('Đổi tên…'), onSelect: () => void ask() },
    !problem && { label: t('Nhân bản'), onSelect: () => void duplicateItems([id]) },
    { label: t('Hiện file'), onSelect: () => void revealFile(id) },
    '-',
    { label: t('Xóa'), danger: true, onSelect: () => void removeItems([id]) },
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
                ? t('Thu lại {name}', { name: node.name })
                : t('Mở ra {name}', { name: node.name })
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
            <span>{node.name}</span>
            {(problem || broken || lost) && (
              <TriangleAlert size={13} aria-label={t('Có nguồn hỏng')} className={styles.warn} />
            )}
          </button>
          <Menu align="end" items={menu}>
            <IconButton
              label={t('Việc khác với {name}', { name: node.name })}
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
                  active &&
                  picked?.kind !== 'draft' &&
                  picked !== undefined &&
                  picked.id === part.id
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
