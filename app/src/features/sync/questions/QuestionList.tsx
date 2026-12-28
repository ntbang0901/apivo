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
 * Gom theo collection chứa nó, theo thứ tự trong cây, rồi tới những loại khác. Không xếp theo mục nào
 * đụng trước, vì trả lời xong mục đó thì cả danh sách đảo chỗ.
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
  // Đi bằng mũi tên hay hai nút bên trên thì dòng đang mở có thể nằm ngoài phần nhìn thấy.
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
  // Lên xuống trong danh sách thì mở luôn mục đó, như danh sách bên trái của một hộp thư.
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
