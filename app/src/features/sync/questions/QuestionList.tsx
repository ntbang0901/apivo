import { FileText } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef } from 'react';
import type { QuestionView } from '@/engine/api';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { GLOBALS, nodeOf, pathTo, useTree } from '@/state/tree';
import { ItemName, namedOr } from '@/ui/ItemName';
import { partKind } from '../words';
import styles from './questions.module.css';

export interface Group {
  key: string;
  title: string;
  questions: QuestionView[];
}

/**
 * Grouped by the collection holding them, in tree order, then other kinds. Not sorted by which clashed first,
 * since answering it would reshuffle the whole list.
 */
export function groupsOf(list: QuestionView[]): Group[] {
  const groups = new Map<string, Group>();
  for (const question of list) {
    const root = pathTo(question.item)[0];
    const owner = root?.kind === 'collection' ? root : null;
    const key = owner?.id ?? question.kind;
    const title = owner ? namedOr(owner.name) : partKind(question.kind);
    const group = groups.get(key) ?? { key, title, questions: [] };
    group.questions.push(question);
    groups.set(key, group);
  }
  const { collections } = useTree.getState();
  const rank = ({ key }: Group) => {
    const at = collections.indexOf(key);
    return at < 0 ? collections.length : at;
  };
  return [...groups.values()].sort((a, b) => rank(a) - rank(b) || (a.key < b.key ? -1 : 1));
}

function Row({ question, isOpen, onOpen }: { question: QuestionView } & RowProps) {
  const node = nodeOf(question.item);
  const spots = Math.max(question.spots.length, 1);
  const row = useRef<HTMLButtonElement>(null);
  // Moving with arrows or the two buttons above, the open row may be outside the view.
  useEffect(() => {
    if (isOpen) row.current?.scrollIntoView?.({ block: 'nearest' });
  }, [isOpen]);
  return (
    <button
      ref={row}
      type="button"
      className={styles.item}
      aria-current={isOpen || undefined}
      tabIndex={isOpen ? 0 : -1}
      title={namedOr(question.name)}
      onClick={onOpen}
    >
      {node ? <ItemIcon node={node} column /> : <FileText size={14} aria-hidden />}
      <span className={styles.itemName}>
        {question.item === GLOBALS ? t('Globals') : <ItemName name={question.name} />}
      </span>
      <span className={styles.badge}>
        <span aria-hidden>{spots}</span>
        <span className="sr-only">
          {t('{count} {count:difference|differences}', { count: spots })}
        </span>
      </span>
    </button>
  );
}

interface RowProps {
  isOpen: boolean;
  onOpen: () => void;
}

interface Props {
  groups: Group[];
  open: string | undefined;
  onOpen: (id: string) => void;
}

export function QuestionList({ groups, open, onOpen }: Props) {
  // Moving up and down the list opens the item, like the left list of a mail client.
  const move = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const rows = [...event.currentTarget.querySelectorAll('button')];
    const next = rows[rows.indexOf(document.activeElement as HTMLButtonElement) + step];
    next?.focus();
    next?.click();
  };
  return (
    <nav className={styles.items} aria-label={t('Items with conflicts')} onKeyDown={move}>
      {groups.map(({ key, title, questions }) => (
        <section key={key} aria-label={title}>
          <h3 className={styles.group} title={title}>
            {title}
          </h3>
          {questions.map((question) => (
            <Row
              key={question.id}
              question={question}
              isOpen={question.id === open}
              onOpen={() => onOpen(question.id)}
            />
          ))}
        </section>
      ))}
    </nav>
  );
}
