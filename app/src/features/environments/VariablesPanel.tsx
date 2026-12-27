import clsx from 'clsx';
import { Braces, Lock, Pencil, Plus } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { shownValue, variableState } from '@/editor/template';
import { VariableCard } from '@/editor/VariableCard';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useDoc } from '@/state/docs';
import { inheritedAuth, inheritedHeaders, useLevels, useParent } from '@/state/inherited';
import { showSection } from '@/state/sections';
import { openItem, type TabData } from '@/state/tabs';
import { GLOBALS, useTree } from '@/state/tree';
import { TRIAL } from '@/state/trials';
import {
  chooseEnvironment,
  findVariable,
  originOf,
  useActiveEnvironment,
  useVariables,
} from '@/state/variables';
import { useVaultItems, VAULT, vaultItemOf, vaultTrouble } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { saveToVariable } from '../parts/SaveValue';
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
  const used = useUsed(id, variables);
  const [query, setQuery] = useState('');
  const [editing, setEditing] = useState<Editing | null>(null);
  const isShown = (name: string) => !query || score(query, name) > 0;
  const edit = (name: string, from: VisibleVariable[]) => (element: HTMLElement) =>
    setEditing({ name, place: element, variables: from });

  const shown = used.filter(isShown);
  const isLacking = (name: string) => ['unknown', 'empty'].includes(variableState(name, variables));
  const usedGroup = (title: string, names: string[]) =>
    names.length > 0 && (
      <Group title={title}>
        {names.map((name) => (
          <Row
            key={name}
            name={name}
            variable={findVariable(variables, name)}
            onEdit={edit(name, variables)}
            showOrigin
          />
        ))}
      </Group>
    );

  return (
    <>
      {!isEnvironment && <Tools id={id} />}
      {variables.length > 0 || used.length > 0 ? (
        <div className={styles.filter}>
          <SearchField label={t('Tìm biến')} value={query} onChange={setQuery} />
        </div>
      ) : (
        <Nothing />
      )}
      {usedGroup(t('Cần điền'), shown.filter(isLacking))}
      {usedGroup(
        t('Request này dùng'),
        shown.filter((name) => !isLacking(name)),
      )}
      {byScope(variables.filter(({ name, origin }) => origin !== 'dataset' && isShown(name))).map(
        ([first, list]) => (
          <Group
            key={first.scope}
            title={originOf(first)}
            action={
              first.scope !== TRIAL && (
                <IconButton
                  label={t('Mở {name}', { name: originOf(first) })}
                  icon={Pencil}
                  size="sm"
                  onClick={() => {
                    if (first.scope === VAULT) return openVault();
                    if (first.origin === 'collection')
                      showSection('group', first.scope, 'variables');
                    openItem(first.scope);
                  }}
                />
              )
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
        ),
      )}
      {editing && <VariableCard {...editing} editNow onClose={() => setEditing(null)} />}
    </>
  );
}

function useUsed(id: string, variables: VisibleVariable[]): string[] {
  const doc = useDoc(id);
  const levels = useLevels(id);
  if (!doc || !('url' in doc)) return [];
  // gRPC gửi metadata thay cho header, và các tin thay cho body.
  const item =
    doc.kind === 'grpc'
      ? {
          ...doc,
          params: [],
          pathParams: [],
          headers: doc.metadata,
          message: { text: doc.messages.map((one) => one.text).join('\n') },
        }
      : doc;
  const headers = inheritedHeaders(levels, item.headers).map(({ value }) => value);
  return usedNames(item, [headers, item.auth ? null : inheritedAuth(levels)?.value], variables);
}

/** Đổi môi trường và thêm biến ngay ở đây, không phải rời request đang soạn. */
function Tools({ id }: { id: string }) {
  const { environments, nodes } = useTree();
  const active = useActiveEnvironment();
  const add = (secret: boolean) => void saveToVariable({ id, name: '', secret });
  return (
    <div className={styles.tools}>
      <Select<string | null>
        label={t('Môi trường đang dùng')}
        value={active}
        options={[
          { value: null, label: t('Không dùng môi trường') },
          ...environments.map((one) => ({ value: one, label: nodes[one]?.name ?? one })),
        ]}
        onChange={chooseEnvironment}
      />
      <Menu
        align="end"
        items={[
          { label: t('Thêm biến'), icon: Braces, onSelect: () => add(false) },
          { label: t('Thêm bí mật'), icon: Lock, onSelect: () => add(true) },
        ]}
      >
        <IconButton label={t('Thêm biến hoặc bí mật')} icon={Plus} />
      </Menu>
    </div>
  );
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
          {variable.empty ? (
            <em>{variable.secret ? t('Chưa có trên máy này') : t('trống')}</em>
          ) : (
            shownValue(variable)
          )}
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
