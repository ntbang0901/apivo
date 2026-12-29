import { Popover as Base } from '@base-ui/react/popover';
import clsx from 'clsx';
import { ChevronDown, GitBranch, Search, Star, TriangleAlert } from 'lucide-react';
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from 'react';
import { create } from 'zustand';
import type { KnownWorkspace } from '@/engine/api';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { score } from '@/search/match';
import { lookOf } from '@/state/look';
import { describeScratch, loadScratch, useScratch } from '@/state/scratch';
import { openScratch, useSession, workspaceTitle } from '@/state/session';
import { inUse, loadKnown, useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { PathText } from './PathText';
import { runCommand } from './registry';
import { ScratchStrip } from './Scratch';
import { WorkspaceMark } from './WorkspaceMark';
import { WorkspacePreview } from './WorkspacePreview';
import styles from './WorkspaceSwitcher.module.css';
import { openApart, troubleOf, visit, workspaceMenu } from './workspaceActions';

/** Opens by button or shortcut. */
export const useSwitcher = create<{ open: boolean }>(() => ({ open: false }));
const setOpen = (open: boolean) => useSwitcher.setState({ open });

export function WorkspaceSwitcher() {
  const workspace = useSession((state) => state.workspace);
  const open = useSwitcher((state) => state.open);
  const input = useRef<HTMLInputElement>(null);
  const name = workspaceTitle(workspace);
  return (
    <Base.Root open={open} onOpenChange={setOpen}>
      <Base.Trigger
        className={styles.trigger}
        aria-label={t('Switch workspace, {name} is open', { name })}
      >
        <WorkspaceMark name={name} look={workspace && lookOf(workspace)} />
        <span className={styles.name}>{name}</span>
        <ChevronDown size={13} aria-hidden className={styles.arrow} />
      </Base.Trigger>
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={6} align="start">
          <Base.Popup
            className={styles.popup}
            initialFocus={input}
            aria-label={t('Switch workspace')}
          >
            <Switcher input={input} />
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

function find(list: KnownWorkspace[], query: string): KnownWorkspace[] {
  if (!query.trim()) return list;
  return list
    .map((known) => ({ known, points: score(query, known.name, known.path) }))
    .filter(({ points }) => points > 0)
    .toSorted((a, b) => b.points - a.points)
    .map(({ known }) => known);
}

function Switcher({ input }: { input: React.RefObject<HTMLInputElement | null> }) {
  const known = useKnown((state) => state.list);
  const current = useSession((state) => state.workspace?.id);
  const isScratch = useSession((state) => state.workspace?.scratch);
  const [query, setQuery] = useState('');
  const [pointed, setPointed] = useState<string | null>(null);
  const preview = useRef<HTMLDivElement>(null);
  // The Git branch and folder location may have changed outside the app.
  useEffect(() => {
    void loadKnown().catch(() => {});
    void loadScratch().catch(() => {});
  }, []);
  const list = useMemo(() => find(inUse(known), query), [known, query]);
  // Opening the switcher then pressing Enter goes to another workspace, not reopen the current one.
  const start = query ? 0 : list.findIndex(({ id }) => id !== current);
  const found = list.findIndex(({ id }) => id === pointed);
  const index = found >= 0 ? found : Math.max(0, start);
  const chosen = list[index];

  const choose = (target: KnownWorkspace | undefined, apart: boolean) => {
    if (!target) return;
    setOpen(false);
    if (apart && platform.openWindow && !troubleOf(target)) void openApart(target.path);
    else void visit(target);
  };
  const point = (next: number) => setPointed(list[next]?.id ?? null);
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing || list.length === 0) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const atEnd = event.currentTarget.selectionStart === query.length;
    if (step) point((list.length + index + step) % list.length);
    else if (event.key === 'Enter') choose(chosen, event.metaKey || event.ctrlKey);
    else if (event.key === 'ArrowRight' && atEnd) preview.current?.querySelector('button')?.focus();
    else return;
    event.preventDefault();
  };

  return (
    <>
      {isScratch && <ScratchStrip onLeave={() => setOpen(false)} />}
      <div className={styles.search}>
        <Search size={14} aria-hidden />
        <input
          ref={input}
          role="combobox"
          aria-expanded
          aria-controls="switcher"
          aria-activedescendant={chosen ? `switcher-${chosen.id}` : undefined}
          aria-label={t('Find a workspace')}
          placeholder={t('Search by name or folder')}
          value={query}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => {
            setQuery(event.target.value);
            setPointed(null);
          }}
          onKeyDown={onKeyDown}
        />
      </div>
      <div className={styles.columns}>
        <div id="switcher" role="listbox" aria-label={t('Workspaces')} className={styles.list}>
          {list.map((workspace) => (
            <Row
              key={workspace.id}
              known={workspace}
              current={workspace.id === current}
              pointed={workspace === chosen}
              onPoint={() => setPointed(workspace.id)}
              onChoose={(apart) => choose(workspace, apart)}
            />
          ))}
          {list.length === 0 && (
            // The scratch area is not in the list, so a new machine standing there has an empty list.
            <p className={styles.none}>
              {query ? t('No matching workspace') : t('No other workspace yet')}
            </p>
          )}
        </div>
        {chosen && (
          <div ref={preview} className={styles.preview}>
            <WorkspacePreview
              key={chosen.id}
              known={chosen}
              onOpen={(apart) => choose(chosen, apart)}
              onBack={() => input.current?.focus()}
              onLeave={() => setOpen(false)}
            />
          </div>
        )}
      </div>
      {!isScratch && <ScratchRow />}
      <Footer />
    </>
  );
}

/** The scratch area stands apart below the workspaces, only when it holds something. */
function ScratchRow() {
  const contents = useScratch((state) => state.contents);
  if (!contents?.something) return null;
  const open = () => {
    setOpen(false);
    void openScratch();
  };
  return (
    <button type="button" className={styles.scratch} onClick={open}>
      <WorkspaceMark name={t('Scratch space')} look={null} />
      <span className={styles.name}>{t('Scratch space')}</span>
      <span className={styles.path}>{describeScratch(contents)}</span>
    </button>
  );
}

function Footer() {
  const run = (id: string) => {
    setOpen(false);
    runCommand(id);
  };
  return (
    <footer className={styles.footer}>
      <Button size="sm" variant="ghost" onClick={() => run('workspace.create')}>
        {t('Create workspace…')}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => run('workspace.open')}>
        {t('Open folder…')}
      </Button>
      <span className={styles.gap} />
      <Button size="sm" variant="ghost" onClick={() => run('workspace.settings')}>
        {t('Workspace settings')}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => run('workspace.manage')}>
        {t('All workspaces')}
      </Button>
    </footer>
  );
}

interface RowProps {
  known: KnownWorkspace;
  current: boolean;
  pointed: boolean;
  onPoint: () => void;
  onChoose: (apart: boolean) => void;
}

function Row({ known, current, pointed, onPoint, onChoose }: RowProps) {
  const { id, name, path, branch, starred, look } = known;
  const trouble = troubleOf(known);
  return (
    <ContextMenu items={() => workspaceMenu(known)}>
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: arrows and Enter are handled by the search box above */}
      <div
        ref={(row) => {
          if (pointed) row?.scrollIntoView({ block: 'nearest' });
        }}
        id={`switcher-${id}`}
        role="option"
        tabIndex={-1}
        aria-selected={pointed}
        className={clsx(styles.row, pointed && styles.pointed)}
        onPointerMove={onPoint}
        onContextMenu={onPoint}
        onClick={(event) => onChoose(event.metaKey || event.ctrlKey)}
      >
        <WorkspaceMark name={name} look={look} />
        <span className={styles.words}>
          <span className={styles.title}>
            <span className={styles.name}>{name}</span>
            {starred && <Star size={12} aria-label={t('Starred')} className={styles.star} />}
            {current && <span className={styles.now}>{t('open')}</span>}
          </span>
          <PathText path={path} className={styles.path} />
        </span>
        {trouble ? (
          <TriangleAlert size={14} aria-label={trouble} className={styles.warn} />
        ) : (
          branch && (
            <span className={styles.branch} title={branch}>
              <GitBranch size={12} aria-hidden />
              <span>{branch}</span>
            </span>
          )
        )}
      </div>
    </ContextMenu>
  );
}
