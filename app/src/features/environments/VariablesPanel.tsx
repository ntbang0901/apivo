import clsx from 'clsx';
import { Braces, Lock, Pencil, Plus } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { shownValue } from '@/editor/template';
import { VariableCard } from '@/editor/VariableCard';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useDoc } from '@/state/docs';
import { inheritedAuth, inheritedHeaders, useLevels, useParent } from '@/state/inherited';
import { showSection } from '@/state/sections';
import { openItem, type TabData } from '@/state/tabs';
import { GLOBALS, useTree } from '@/state/tree';
import { findVariable, originOf, useVariables } from '@/state/variables';
import { useVaultItems, VAULT, vaultItemOf, vaultTrouble } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { addEnvironment } from './actions';
import { usedNames } from './used';
import styles from './VariablesPanel.module.css';

interface Editing {
  name: string;
  place: HTMLElement;
  variables: VisibleVariable[];
}

/** Khung phải: request đang mở dùng biến nào, và mọi biến dùng được ở đây. */
export function VariablesPanel({ tab: { id } }: { tab: TabData }) {
  const node = useTree(({ nodes }) => nodes[id]);
  const parent = useParent(id);
  const isEnvironment = node?.kind === 'environment';
  const place = isEnvironment ? null : node ? id : parent;
  const variables = useVariables(place, isEnvironment && id !== GLOBALS ? id : undefined);
  const used = useUsed(id);
  const [query, setQuery] = useState('');
  const [editing, setEditing] = useState<Editing | null>(null);
  const isShown = (name: string) => !query || score(query, name) > 0;
  const edit = (name: string, from: VisibleVariable[]) => (element: HTMLElement) =>
    setEditing({ name, place: element, variables: from });

  if (!variables.length && !used.length) return <Nothing />;
  return (
    <>
      <div className={styles.filter}>
        <SearchField label={t('Tìm biến')} value={query} onChange={setQuery} />
      </div>
      {used.some(isShown) && (
        <Group title={t('Request này dùng')}>
          {used.filter(isShown).map((name) => (
            <Row
              key={name}
              name={name}
              variable={findVariable(variables, name)}
              onEdit={edit(name, variables)}
              showOrigin
            />
          ))}
        </Group>
      )}
      {byScope(variables.filter(({ name }) => isShown(name))).map(([first, list]) => (
        <Group
          key={first.scope}
          title={originOf(first)}
          action={
            <IconButton
              label={t('Mở {name}', { name: originOf(first) })}
              icon={Pencil}
              size="sm"
              onClick={() => {
                if (first.scope === VAULT) return openVault();
                if (first.origin === 'collection') showSection('group', first.scope, 'variables');
                openItem(first.scope);
              }}
            />
          }
        >
          {list.map((variable) => (
            <Row
              key={variable.name}
              name={variable.name}
              variable={variable}
              onEdit={edit(variable.name, [{ ...variable, shadowed: false }])}
            />
          ))}
        </Group>
      ))}
      {editing && <VariableCard {...editing} editNow onClose={() => setEditing(null)} />}
    </>
  );
}

function useUsed(id: string): string[] {
  const doc = useDoc(id);
  const levels = useLevels(id);
  if (doc?.kind !== 'request') return [];
  const headers = inheritedHeaders(levels, doc.headers).map(({ value }) => value);
  return usedNames(doc, [headers, doc.auth ? null : inheritedAuth(levels)?.value]);
}

/** Danh sách đã theo thứ tự ưu tiên, nên các biến cùng nơi luôn đứng cạnh nhau. */
function byScope(variables: VisibleVariable[]): [VisibleVariable, VisibleVariable[]][] {
  const groups = new Map<string, [VisibleVariable, VisibleVariable[]]>();
  for (const variable of variables) {
    const group = groups.get(variable.scope);
    if (group) group[1].push(variable);
    else groups.set(variable.scope, [variable, [variable]]);
  }
  return [...groups.values()];
}

function Group({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className={styles.group}>
      <header className={styles.header}>
        <h3 className={styles.title}>{title}</h3>
        {action}
      </header>
      {children}
    </section>
  );
}

interface RowProps {
  name: string;
  variable: VisibleVariable | undefined;
  showOrigin?: boolean;
  onEdit: (element: HTMLElement) => void;
}

function Row({ name, variable, showOrigin = false, onEdit }: RowProps) {
  const hidden = variable?.shadowed;
  const items = useVaultItems();
  const inVault = vaultItemOf(name) ?? variable?.fromVault ?? null;
  const trouble = inVault === null ? null : vaultTrouble(inVault, items);
  return (
    <button
      type="button"
      className={clsx(styles.row, hidden && styles.hidden)}
      title={hidden ? t('Có biến cùng tên ở nơi được ưu tiên hơn') : undefined}
      onClick={(event) => onEdit(event.currentTarget)}
    >
      <span className={styles.name}>{name}</span>
      {trouble ? (
        <span className={styles.missing}>{trouble}</span>
      ) : variable ? (
        <span className={styles.value}>
          {variable.secret && <Lock size={11} aria-label={t('Bí mật')} />}
          {shownValue(variable) || <em>{t('trống')}</em>}
        </span>
      ) : (
        <span className={styles.missing}>{t('Chưa có biến này')}</span>
      )}
      {showOrigin && variable && <span className={styles.origin}>{originOf(variable)}</span>}
    </button>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={Braces}
      title={t('Chưa có biến nào')}
      actions={
        <Button icon={Plus} onClick={() => void addEnvironment()}>
          {t('Tạo môi trường')}
        </Button>
      }
    >
      {t('Viết {place} trong URL, header hoặc body, rồi đặt giá trị cho nó ở đây.', {
        place: '{{host}}',
      })}
    </EmptyState>
  );
}
