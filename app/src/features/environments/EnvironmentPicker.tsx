import clsx from 'clsx';
import {
  Check,
  ChevronDown,
  CircleOff,
  Columns3,
  Globe,
  Layers,
  MoreHorizontal,
  Plus,
  Variable,
} from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useState } from 'react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { useSidePanel } from '@/shell/areas';
import { ItemIcon } from '@/shell/ItemIcon';
import { contributions } from '@/shell/registry';
import { chainOf, useActiveCollection, usePins } from '@/state/pins';
import { openItem, useTabs } from '@/state/tabs';
import { GLOBALS, nameOf, useTree } from '@/state/tree';
import { chooseEnvironment, useActiveEnvironment } from '@/state/variables';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { Popover } from '@/ui/Popover';
import { SearchField } from '@/ui/TextField';
import { Tooltip } from '@/ui/Tooltip';
import { addEnvironment, openCompare, useEnvironmentsView } from './actions';
import styles from './EnvironmentPicker.module.css';
import { leavePicker, pickerMenu } from './menu';

/** The environment button at the end of the tab row. Every request uses this environment. */
export function EnvironmentPicker() {
  const active = useActiveEnvironment();
  const node = useTree(({ nodes }) => (active ? nodes[active] : undefined));
  const open = useEnvironmentsView(({ picking }) => picking);
  const name = node ? namedOr(node.name) : t('No environment');
  return (
    <div className={styles.group}>
      <div className={styles.pill} data-tour="environment">
        <Popover
          bare
          title={t('Choose environment')}
          open={open}
          onOpenChange={(picking) => useEnvironmentsView.setState({ picking })}
          trigger={
            <button
              type="button"
              className={styles.picker}
              data-none={!node || undefined}
              aria-label={t('Environment: {name}', { name })}
            >
              {node ? <ItemIcon node={node} /> : <Layers size={14} aria-hidden />}
              <span className={styles.name}>{name}</span>
              <ChevronDown size={13} aria-hidden className={styles.arrow} />
            </button>
          }
        >
          <Choices />
        </Popover>
        <VariablesButton />
      </div>
    </div>
  );
}

/** Opens the Variables panel right next to the environment that decides their values. */
function VariablesButton() {
  const [panel, show] = useSidePanel();
  const active = useTabs((state) => state.active);
  const variables = contributions('sidePanels').find(({ id }) => id === 'variables');
  if (!variables?.accepts(active)) return null;
  const isOpen = panel === variables.id;
  return (
    <Tooltip content={variables.title()}>
      <button
        type="button"
        className={styles.variables}
        aria-label={t('Request variables')}
        aria-pressed={isOpen}
        onClick={() => show(isOpen ? null : variables.id)}
      >
        <Variable size={15} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      </button>
    </Tooltip>
  );
}

const choose = (id: string | null) => leavePicker(() => chooseEnvironment(id));

function Choices() {
  const [query, setQuery] = useState('');
  const { environments, nodes } = useTree();
  const active = useActiveEnvironment();
  const collection = useActiveCollection();
  const pins = usePins(collection);
  const shown = (ids: string[]) =>
    ids
      .map((id) => nodes[id])
      .filter((node) => node !== undefined)
      .filter((node) => !query || score(query, node.name) > 0);
  const pinned = shown(pins);
  const others = shown(environments.filter((id) => !pins.includes(id)));
  const isEmpty = !pinned.length && !others.length;
  const row = (node: TreeNode) => (
    <Row
      key={node.id}
      node={node}
      active={node.id === active}
      note={node.id === pins[0] && t('default')}
    />
  );
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only adds arrow keys for the buttons inside
    <div className={styles.choices} onKeyDown={walk}>
      <div className={styles.search}>
        <SearchField
          label={t('Find an environment')}
          value={query}
          onChange={setQuery}
          onKeyDown={(event) => {
            const [first] = [...pinned, ...others];
            if (event.key === 'Enter' && !event.nativeEvent.isComposing && query && first) {
              event.preventDefault();
              choose(first.id);
            }
          }}
        />
      </div>
      <div className={styles.list}>
        {pinned.length > 0 && collection && (
          <Group title={t('Pinned to {name}', { name: namedOr(nodes[collection]?.name) })}>
            {pinned.map(row)}
          </Group>
        )}
        {others.length > 0 && (
          <Group title={pinned.length > 0 ? t('Other environments') : null}>
            {others.map(row)}
          </Group>
        )}
        {isEmpty && (
          <p className={styles.nothing}>
            {query
              ? t('No environment has a name like that.')
              : t(
                  'Each environment holds one set of values, such as the server address for testing or for production.',
                )}
          </p>
        )}
        {!query && environments.length > 0 && (
          <button
            type="button"
            data-walk
            aria-pressed={!active}
            className={clsx(styles.none, !active && styles.chosen)}
            onClick={() => choose(null)}
          >
            <CircleOff size={14} aria-hidden />
            {t('No environment')}
            {!active && <Check size={14} aria-hidden className={styles.check} />}
          </button>
        )}
      </div>
      <Order active={active} collection={collection} />
      <footer className={styles.footer}>
        <Button size="sm" variant="ghost" icon={Plus} onClick={() => leavePicker(addEnvironment)}>
          {t('New environment')}
        </Button>
        <span className={styles.space} />
        {environments.length > 1 && (
          <IconButton
            label={t('Compare environments')}
            icon={Columns3}
            onClick={() => leavePicker(openCompare)}
          />
        )}
        <IconButton
          label={t('Globals')}
          icon={Globe}
          onClick={() => leavePicker(() => openItem(GLOBALS))}
        />
      </footer>
    </div>
  );
}

function Group({ title, children }: { title: string | null; children: ReactNode }) {
  return (
    <section aria-label={title ?? t('Environments')}>
      {title && <h3 className={styles.title}>{title}</h3>}
      <ul className={styles.rows}>{children}</ul>
    </section>
  );
}

interface RowProps {
  node: TreeNode;
  active: boolean;
  note: string | false;
}

function Row({ node, active, note }: RowProps) {
  const { id, name } = node;
  return (
    <li className={clsx(styles.row, active && styles.chosen)}>
      <button
        type="button"
        data-walk
        aria-pressed={active}
        className={styles.choose}
        onClick={() => choose(id)}
      >
        <ItemIcon node={node} />
        <span className={styles.name}>
          <ItemName name={name} />
        </span>
        {note && <span className={styles.note}>{note}</span>}
        {active && <Check size={14} aria-hidden className={styles.check} />}
      </button>
      <Menu align="end" items={() => pickerMenu(id)}>
        <IconButton
          label={t('More actions for {name}', { name: namedOr(name) })}
          icon={MoreHorizontal}
          size="sm"
          className={styles.more}
        />
      </Menu>
    </li>
  );
}

/** With several environments in effect it must show which overrides which. */
function Order({ active, collection }: { active: string | null; collection: string | null }) {
  const nodes = useTree((state) => state.nodes);
  const chain = chainOf(active, nodes);
  if (chain.length < 2) return null;
  const places = [...chain, ...(collection ? [collection] : []), GLOBALS];
  const names = places.map((id) => nameOf(nodes[id] ?? { id, name: '' }));
  return (
    <p className={styles.order}>
      {t('In use together, earlier ones win: {names}', {
        names: names.join(' › '),
      })}
    </p>
  );
}

/** Arrows move through environments, to choose without the mouse. */
function walk(event: KeyboardEvent<HTMLElement>): void {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (!step || event.nativeEvent.isComposing || event.defaultPrevented) return;
  const stops = [
    event.currentTarget.querySelector('input'),
    ...event.currentTarget.querySelectorAll<HTMLElement>('[data-walk]'),
  ].filter((one) => one !== null);
  const at = stops.indexOf(document.activeElement as HTMLElement);
  if (at < 0) return;
  event.preventDefault();
  stops[(at + step + stops.length) % stops.length]?.focus();
}
