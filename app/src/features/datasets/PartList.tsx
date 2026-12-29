import { MoreHorizontal, Plus, Table2, Terminal } from 'lucide-react';
import type { ReactNode } from 'react';
import type { DatasetDoc, SourceShape } from '@/engine/api';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { ContextMenu, Menu, type MenuEntry } from '@/ui/Menu';
import { undoable } from '../parts/undo';
import { addFile, namesIn } from './actions';
import { askName } from './askName';
import styles from './PartList.module.css';
import { removePart, renamePart } from './parts';
import { draftOf, type Picked, pick, useDatasets, useDraft, writeDraft } from './state';

const broken = (shape: SourceShape | undefined) =>
  shape && ['missing', 'broken', 'untrusted'].includes(shape.status) ? shape.message : null;

interface Props {
  id: string;
  doc: DatasetDoc;
  /** The open part is on the right. */
  part: Picked | null;
}

/** Left column: the sources, then the views and unsaved query. */
export function PartList({ id, doc, part }: Props) {
  const shapes = useDatasets((state) => state.shapes[id]);
  const draft = useDraft(id);
  const on = (kind: string, of?: string) =>
    part?.kind === kind && (part.kind === 'draft' || part.id === of);

  const menu = (kind: 'source' | 'view', one: { id: string; name: string }): MenuEntry[] => [
    {
      label: t('Rename…'),
      onSelect: async () => {
        const taken = namesIn(doc).filter((name) => name !== one.name);
        const title = kind === 'source' ? t('Rename source') : t('Rename view');
        const name = await askName(title, one.name, taken);
        if (name && name !== one.name) await renamePart(id, kind, one.id, name);
      },
    },
    {
      label: kind === 'source' ? t('Remove source') : t('Remove view'),
      danger: true,
      onSelect: () => void removePart(id, kind, one.id),
    },
  ];
  const dropDraft = () => {
    const typed = draftOf(id);
    writeDraft(id, '');
    const [view] = doc.views;
    if (view) pick(id, { kind: 'view', id: view.id });
    undoable(t('Discarded the unsaved query'), () => {
      writeDraft(id, typed);
      pick(id, { kind: 'draft' });
    });
  };

  return (
    <nav className={styles.list} aria-label={t('Sources and views')}>
      <div className={styles.heading}>
        <h3>{t('Sources')}</h3>
        <IconButton
          label={t('Add a source from a file')}
          icon={Plus}
          size="sm"
          onClick={() => void addFile(id)}
        />
      </div>
      <ul>
        {doc.sources.map((source) => {
          const problem = broken(shapes?.[source.id]);
          return (
            <Row
              key={source.id}
              name={source.name}
              icon={<Table2 size={13} aria-hidden />}
              title={problem ?? source.path}
              problem={Boolean(problem)}
              current={on('source', source.id)}
              onPick={() => pick(id, { kind: 'source', id: source.id })}
              menu={() => menu('source', source)}
            />
          );
        })}
      </ul>
      <div className={styles.heading}>
        <h3>{t('Views')}</h3>
        <IconButton
          label={t('New SQL query')}
          icon={Plus}
          size="sm"
          onClick={() => pick(id, { kind: 'draft' })}
        />
      </div>
      <ul>
        {doc.views.map((view) => (
          <Row
            key={view.id}
            name={view.name}
            icon={<Terminal size={13} aria-hidden />}
            title={view.query}
            current={on('view', view.id)}
            onPick={() => pick(id, { kind: 'view', id: view.id })}
            menu={() => menu('view', view)}
          />
        ))}
        {(part?.kind === 'draft' || draft) && (
          <Row
            name={t('Unsaved query')}
            icon={<Terminal size={13} aria-hidden />}
            title={draft}
            draft
            current={on('draft')}
            onPick={() => pick(id, { kind: 'draft' })}
            menu={() => [{ label: t('Discard this query'), danger: true, onSelect: dropDraft }]}
          />
        )}
      </ul>
    </nav>
  );
}

interface RowProps {
  name: string;
  icon: ReactNode;
  title: string;
  current: boolean;
  problem?: boolean;
  draft?: boolean;
  onPick: () => void;
  menu: () => MenuEntry[];
}

function Row({ name, icon, title, current, problem, draft, onPick, menu }: RowProps) {
  return (
    <li>
      <ContextMenu items={menu}>
        <div className={styles.row} data-current={current}>
          <button
            type="button"
            className={styles.name}
            aria-current={current}
            data-problem={problem}
            title={title}
            onClick={onPick}
          >
            {icon}
            {draft ? <em>{name}</em> : <span>{name}</span>}
            {problem && <span className={styles.mark}>{t('error')}</span>}
          </button>
          <Menu align="end" items={menu}>
            <IconButton
              label={t('More actions for {name}', { name })}
              icon={MoreHorizontal}
              size="sm"
              className={styles.more}
            />
          </Menu>
        </div>
      </ContextMenu>
    </li>
  );
}
