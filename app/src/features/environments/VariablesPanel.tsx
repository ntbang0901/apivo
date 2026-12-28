import { Braces, ChevronDown, Lock, Pencil, Plus } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { VariableCard } from '@/editor/VariableCard';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useDoc } from '@/state/docs';
import { inheritedAuth, inheritedHeaders, useLevels, useParent } from '@/state/inherited';
import { useMemory } from '@/state/memory';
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
import { useVaultItems, VAULT } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { saveToVariable } from '../parts/SaveValue';
import { addEnvironment } from './actions';
import { useFind } from './find';
import { usedNames } from './used';
import { isLacking, VariableRow } from './VariableRow';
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
  const items = useVaultItems();
  const query = useFind((state) => state.queries[id] ?? '');
  const [editing, setEditing] = useState<Editing | null>(null);
  const [isFolded, setFolded] = useMemory('all variables folded', false);
  const isShown = (name: string) => !query || score(query, name) > 0;
  const card = (name: string, from: VisibleVariable[]) => (element: HTMLElement) =>
    setEditing({ name, place: element, variables: from });

  const lacking = (name: string) => isLacking(name, findVariable(variables, name), items);
  // Biến đang thiếu đứng trước, còn lại giữ thứ tự gặp trong request.
  const first = used.filter(isShown).toSorted((a, b) => Number(lacking(b)) - Number(lacking(a)));
  const needs = used.filter(lacking).length;
  const groups = byScope(
    variables.filter(({ name, origin }) => origin !== 'dataset' && isShown(name)),
  );
  const hasGlobals = variables.some(({ scope }) => scope === GLOBALS);

  return (
    <>
      {!isEnvironment && <Tools id={id} />}
      {variables.length === 0 && used.length === 0 ? (
        <Nothing />
      ) : (
        <div className={styles.list}>
          {first.length > 0 && (
            <section aria-label={t('Used by this request')} className={styles.used}>
              <header className={styles.header}>
                <span className={styles.number}>{used.length}</span>
                <h3 className={styles.title}>{t('Used by this request')}</h3>
                {needs > 0 && (
                  <span className={styles.needs}>
                    {t('{count} {count:needs a value|need a value}', { count: needs })}
                  </span>
                )}
              </header>
              {first.map((name) => (
                <VariableRow
                  key={name}
                  name={name}
                  variable={findVariable(variables, name)}
                  onCard={card(name, variables)}
                  used
                />
              ))}
            </section>
          )}
          <button
            type="button"
            className={styles.all}
            aria-expanded={!isFolded}
            onClick={() => setFolded(!isFolded)}
          >
            <ChevronDown size={12} aria-hidden />
            {t('All variables')}
          </button>
          {!isFolded && (
            <>
              {groups.map(([head, list]) => (
                <Group key={head.scope} from={head}>
                  {list.map((variable) => (
                    <VariableRow
                      key={variable.name}
                      name={variable.name}
                      variable={variable}
                      onCard={card(variable.name, [{ ...variable, shadowed: false }])}
                    />
                  ))}
                </Group>
              ))}
              {!hasGlobals && !query && (
                <section aria-label={t('Globals')} className={styles.group}>
                  <header className={styles.header}>
                    <Badge letter="G" tone="globals" />
                    <h3 className={styles.title}>{t('Globals')}</h3>
                  </header>
                  <p className={styles.none}>
                    {t('No global variables yet.')}{' '}
                    <button type="button" className={styles.link} onClick={() => openItem(GLOBALS)}>
                      {t('Add')}
                    </button>
                  </p>
                </section>
              )}
            </>
          )}
        </div>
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
  const auth = item.auth ? null : inheritedAuth(levels)?.value;
  // Proxy riêng của cấp trên mà thiếu biến thì request cũng không gửi được.
  const proxy = [item, ...levels].find(({ settings }) => settings.proxy)?.settings.proxy;
  return usedNames(item, [headers, auth, proxy], variables);
}

/** Đổi môi trường và thêm biến ngay ở đây, không phải rời request đang soạn. */
function Tools({ id }: { id: string }) {
  const { environments, nodes } = useTree();
  const active = useActiveEnvironment();
  const add = (secret: boolean) => void saveToVariable({ id, name: '', secret });
  return (
    <div className={styles.tools}>
      <Select<string | null>
        label={t('Active environment')}
        size="sm"
        value={active}
        options={[
          { value: null, label: t('No environment') },
          ...environments.map((one) => ({ value: one, label: nodes[one]?.name ?? one })),
        ]}
        onChange={chooseEnvironment}
      />
      <Menu
        align="end"
        items={[
          { label: t('Add variable'), icon: Braces, onSelect: () => add(false) },
          { label: t('Add secret'), icon: Lock, onSelect: () => add(true) },
        ]}
      >
        <IconButton label={t('Add variable or secret')} icon={Plus} size="sm" />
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

interface BadgeProps {
  letter: ReactNode;
  tone: string;
}

const Badge = ({ letter, tone }: BadgeProps) => (
  <span aria-hidden className={styles.badge} data-tone={tone}>
    {letter}
  </span>
);

/** Chữ cái nhận ra loại nơi giữ biến: E môi trường, C collection, G toàn cục. */
function badge({ scope, origin }: VisibleVariable): BadgeProps {
  if (scope === VAULT) return { letter: <Lock size={10} />, tone: 'vault' };
  if (scope === TRIAL) return { letter: 'T', tone: 'trial' };
  const letter = { environment: 'E', collection: 'C', globals: 'G', dataset: 'D', vault: 'V' }[
    origin
  ];
  return { letter, tone: origin };
}

function Group({ from, children }: { from: VisibleVariable; children: ReactNode }) {
  const title = originOf(from);
  const open = () => {
    if (from.scope === VAULT) return openVault();
    if (from.origin === 'collection') showSection('group', from.scope, 'variables');
    openItem(from.scope);
  };
  return (
    <section aria-label={title} className={styles.group}>
      <header className={styles.header}>
        <Badge {...badge(from)} />
        <h3 className={styles.title}>{title}</h3>
        {from.scope !== TRIAL && (
          <IconButton
            label={t('Open {name}', { name: title })}
            icon={Pencil}
            size="sm"
            className={styles.open}
            onClick={open}
          />
        )}
      </header>
      {children}
    </section>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={Braces}
      title={t('No variables yet')}
      actions={
        <Button icon={Plus} onClick={() => void addEnvironment()}>
          {t('Create environment')}
        </Button>
      }
    >
      {t('Write {place} in the URL, a header or the body, then set its value here.', {
        place: '{{host}}',
      })}
    </EmptyState>
  );
}
