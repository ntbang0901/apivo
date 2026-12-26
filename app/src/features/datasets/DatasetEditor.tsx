import { Database, FilePlus2, Plus, Table2, Terminal } from 'lucide-react';
import { useEffect, useRef } from 'react';
import type { DatasetDoc, SourceShape, ViewDoc } from '@/engine/api';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { EditorHead } from '../parts/EditorHead';
import { rename } from '../parts/items';
import { addSource } from './AddSourceDialog';
import { pickDataFile, removePart, renamePart } from './actions';
import { askName } from './askName';
import styles from './DatasetEditor.module.css';
import { readShape } from './follow';
import { openGenerate } from './GenerateDialog';
import { QueryPane } from './QueryPane';
import { SourcePane } from './SourcePane';
import { type Picked, pick, useDatasets } from './state';
import { openYaml } from './yaml';

export function DatasetEditor({ id }: { id: string }) {
  const doc = useDoc<'dataset'>(id);
  const sources = JSON.stringify(doc?.sources ?? []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: nguồn đổi thì hỏi lại tình trạng
  useEffect(() => void readShape(id), [id, sources]);
  const picked = useDatasets((state) => state.picked[id]);
  if (!doc) return null;
  const part = shown(doc, picked);
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<Database size={16} aria-hidden />}
        label={t('Tên dataset')}
        onRename={(name) => void rename(id, name)}
      >
        <Button size="sm" onClick={() => void openYaml(id)}>
          {t('Sửa dạng YAML')}
        </Button>
      </EditorHead>
      <div className={styles.body}>
        <Parts id={id} doc={doc} part={part} />
        <div className={styles.main}>
          {!part ? (
            <Empty id={id} doc={doc} />
          ) : part.kind === 'source' ? (
            <SourcePane
              key={part.id}
              id={id}
              doc={doc}
              source={
                doc.sources.find((one) => one.id === part.id) as DatasetDoc['sources'][number]
              }
            />
          ) : (
            <QueryPane
              key={part.kind === 'view' ? part.id : 'draft'}
              id={id}
              doc={doc}
              part={part}
            />
          )}
        </div>
      </div>
    </div>
  );
}

/** Phần người dùng chọn, hoặc phần đầu tiên khi phần đó không còn. */
function shown(doc: DatasetDoc, picked: Picked | undefined): Picked | null {
  if (picked?.kind === 'draft') return picked;
  const list = picked?.kind === 'view' ? doc.views : doc.sources;
  if (picked && list.some((one) => one.id === picked.id)) return picked;
  const [source] = doc.sources;
  if (source) return { kind: 'source', id: source.id };
  const [view] = doc.views;
  return view ? { kind: 'view', id: view.id } : null;
}

export async function addFile(id: string, doc: DatasetDoc): Promise<void> {
  const path = await pickDataFile();
  if (!path) return;
  const taken = doc.sources.map((source) => source.name);
  await addSource({ path, dataset: id, taken, dropped: false });
}

async function renameView(id: string, doc: DatasetDoc, view: ViewDoc): Promise<void> {
  // Trong một dataset, tên nguồn và tên view không được trùng nhau.
  const others = doc.views.filter((one) => one.id !== view.id);
  const taken = [...doc.sources, ...others].map((one) => one.name);
  const name = await askName(t('Đổi tên view'), view.name, taken);
  if (name && name !== view.name) await renamePart(id, 'view', view.id, name);
}

function Empty({ id, doc }: { id: string; doc: DatasetDoc }) {
  return (
    <EmptyState
      icon={Database}
      title={t('Dataset chưa có nguồn')}
      actions={
        <>
          <Button icon={FilePlus2} onClick={() => void addFile(id, doc)}>
            {t('Chọn file…')}
          </Button>
          <Button onClick={() => void openGenerate(id)}>{t('Sinh dữ liệu…')}</Button>
        </>
      }
    >
      {t('Mỗi nguồn là một bảng hỏi được bằng SQL.')}
    </EmptyState>
  );
}

const broken = (shape: SourceShape | undefined) =>
  shape && ['missing', 'broken', 'untrusted'].includes(shape.status) ? shape.message : null;

/** Cột bên trái: các nguồn rồi tới các view. */
function Parts({ id, doc, part }: { id: string; doc: DatasetDoc; part: Picked | null }) {
  const shapes = useDatasets((state) => state.shapes[id]);
  const box = useRef<HTMLElement>(null);
  const on = (kind: string, of?: string) =>
    part?.kind === kind && (part.kind === 'draft' || part.id === of);
  return (
    <nav ref={box} className={styles.parts} aria-label={t('Nguồn và view')}>
      <div className={styles.heading}>
        <h3>{t('Các nguồn')}</h3>
        <IconButton
          label={t('Thêm nguồn từ file')}
          icon={Plus}
          size="sm"
          onClick={() => void addFile(id, doc)}
        />
      </div>
      <ul>
        {doc.sources.map((source) => {
          const problem = broken(shapes?.[source.id]);
          return (
            <li key={source.id}>
              <ContextMenu
                items={() => [
                  {
                    label: t('Bỏ nguồn'),
                    danger: true,
                    onSelect: () => void removePart(id, 'source', source.id),
                  },
                ]}
              >
                <button
                  type="button"
                  aria-current={on('source', source.id)}
                  data-problem={problem !== null && problem !== undefined}
                  title={problem ?? source.path}
                  onClick={() => pick(id, { kind: 'source', id: source.id })}
                >
                  <Table2 size={13} aria-hidden />
                  <span>{source.name}</span>
                  {problem && <span className={styles.mark}>{t('lỗi')}</span>}
                </button>
              </ContextMenu>
            </li>
          );
        })}
      </ul>
      <div className={styles.heading}>
        <h3>View</h3>
        <IconButton
          label={t('Câu SQL mới')}
          icon={Plus}
          size="sm"
          onClick={() => pick(id, { kind: 'draft' })}
        />
      </div>
      <ul>
        {doc.views.map((view) => (
          <li key={view.id}>
            <ContextMenu
              items={() => [
                { label: t('Đổi tên…'), onSelect: () => void renameView(id, doc, view) },
                {
                  label: t('Bỏ view'),
                  danger: true,
                  onSelect: () => void removePart(id, 'view', view.id),
                },
              ]}
            >
              <button
                type="button"
                aria-current={on('view', view.id)}
                title={view.query}
                onClick={() => pick(id, { kind: 'view', id: view.id })}
              >
                <Terminal size={13} aria-hidden />
                <span>{view.name}</span>
              </button>
            </ContextMenu>
          </li>
        ))}
        {part?.kind === 'draft' && (
          <li>
            <button type="button" aria-current="true">
              <Terminal size={13} aria-hidden />
              <em>{t('Câu chưa lưu')}</em>
            </button>
          </li>
        )}
      </ul>
    </nav>
  );
}
