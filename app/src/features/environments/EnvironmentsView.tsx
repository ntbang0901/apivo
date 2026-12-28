import clsx from 'clsx';
import {
  Circle,
  CircleCheck,
  Globe,
  Layers,
  MoreHorizontal,
  Plus,
  TriangleAlert,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { rename } from '@/features/parts/items';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { ItemIcon } from '@/shell/ItemIcon';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useSettings } from '@/state/settings';
import { useSidebarQuery } from '@/state/sidebarQuery';
import { openItem, useTabs } from '@/state/tabs';
import { GLOBALS, useTree } from '@/state/tree';
import { chooseEnvironment, useActiveEnvironment } from '@/state/variables';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { ContextMenu, Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { RenameInput } from '@/ui/RenameInput';
import { Tooltip } from '@/ui/Tooltip';
import { addEnvironment, useEnvironmentsView } from './actions';
import styles from './EnvironmentsView.module.css';
import { menuFor } from './menu';

const open = (id: string, preview = false) =>
  openItem(id, { preview: preview && useSettings.getState().previewTabs });

export const useEnvironmentMatches = (query: string): number =>
  useTree(
    ({ environments, nodes }) =>
      environments.filter((id) => score(query, nodes[id]?.name ?? '') > 0).length,
  );

export function EnvironmentsView() {
  const { environments, nodes } = useTree();
  const query = useSidebarQuery((state) => state.query);
  const active = useActiveEnvironment();
  const shown = environments
    .map((id) => nodes[id])
    .filter((node) => node !== undefined)
    .filter((node) => !query || score(query, node.name) > 0);
  const globals = nodes[GLOBALS];
  return (
    <SidebarFrame
      title={t('Environments')}
      actions={
        <IconButton
          label={t('New environment')}
          icon={Plus}
          size="sm"
          onClick={() => void addEnvironment()}
        />
      }
    >
      <ContextMenu
        items={(target) => {
          const id = target.closest<HTMLElement>('[data-id]')?.dataset.id;
          return id ? menuFor(id) : [];
        }}
      >
        <div className={styles.content}>
          <ul className={styles.list} aria-label={t('Environments')}>
            {shown.map((node) => (
              <Row key={node.id} node={node} used={node.id === active} />
            ))}
          </ul>
          {environments.length === 0 && (
            <EmptyState
              icon={Layers}
              title={t('No environments yet')}
              actions={
                <Button icon={Plus} onClick={() => void addEnvironment()}>
                  {t('Create environment')}
                </Button>
              }
            >
              {t(
                'Each environment holds one set of values, such as the server address for testing or for production.',
              )}
            </EmptyState>
          )}
          {globals && <GlobalsRow />}
        </div>
      </ContextMenu>
    </SidebarFrame>
  );
}

function Row({ node, used }: { node: TreeNode; used: boolean }) {
  const { id, name, problem } = node;
  const renaming = useEnvironmentsView((state) => state.renaming === id);
  const current = useTabs((state) => state.active?.id === id);
  const finish = (next: string | null) => {
    useEnvironmentsView.setState({ renaming: null });
    if (next) void rename(id, next);
  };
  return (
    <li data-id={id} className={clsx(styles.row, current && styles.current)}>
      <Tooltip content={used ? t('Stop using') : t('Use this environment')} side="right">
        <button
          type="button"
          aria-pressed={used}
          aria-label={t('Use {name}', { name: namedOr(name) })}
          className={clsx(styles.use, used && styles.used)}
          onClick={() => chooseEnvironment(used ? null : id)}
        >
          {used ? <CircleCheck size={15} aria-hidden /> : <Circle size={15} aria-hidden />}
        </button>
      </Tooltip>
      {renaming ? (
        <RenameInput name={name} onDone={finish} />
      ) : (
        <button
          type="button"
          className={styles.open}
          onClick={() => open(id, true)}
          onDoubleClick={() => open(id)}
        >
          <ItemIcon node={node} />
          <span className={styles.name}>
            <ItemName name={name} />
          </span>
          {problem && (
            <TriangleAlert size={13} aria-label={t('Broken file')} className={styles.broken} />
          )}
        </button>
      )}
      {!renaming && <More id={id} name={namedOr(name)} />}
    </li>
  );
}

function GlobalsRow() {
  const current = useTabs((state) => state.active?.id === GLOBALS);
  return (
    <div data-id={GLOBALS} className={clsx(styles.row, styles.globals, current && styles.current)}>
      <button
        type="button"
        className={styles.open}
        onClick={() => open(GLOBALS, true)}
        onDoubleClick={() => open(GLOBALS)}
      >
        <Globe size={14} aria-hidden />
        <span className={styles.name}>{t('Globals')}</span>
      </button>
      <More id={GLOBALS} name={t('Globals')} />
    </div>
  );
}

function More({ id, name }: { id: string; name: string }) {
  return (
    <span className={styles.more}>
      <Menu align="end" items={() => menuFor(id)}>
        <IconButton
          label={t('More actions for {name}', { name })}
          icon={MoreHorizontal}
          size="sm"
        />
      </Menu>
    </span>
  );
}
