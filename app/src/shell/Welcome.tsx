import {
  FolderInput,
  FolderOpen,
  GraduationCap,
  Map as MapIcon,
  Plus,
  Star,
  X,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { Lockup } from '@/brand/Lockup';
import type { KnownWorkspace, ScratchContents } from '@/engine/api';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { platform } from '@/platform';
import { describeScratch, loadScratch, useScratch } from '@/state/scratch';
import { openScratch, useSession } from '@/state/session';
import { inUse, useKnown } from '@/state/workspaces';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Opening } from './Opening';
import { PathText } from './PathText';
import { contributions, runCommand } from './registry';
import styles from './Welcome.module.css';
import { WorkspaceMark } from './WorkspaceMark';
import { forget, troubleOf, visit, workspaceMenu } from './workspaceActions';
import { pickAndOpen, startCreating } from './workspaces';

export function Welcome() {
  const problem = useSession((state) => state.problem);
  const known = useKnown((state) => state.list);
  const list = inUse(known);
  const left = useScratch(({ contents }) => (contents?.something ? contents : null));
  useEffect(() => void loadScratch().catch(() => {}), []);
  const isReturning = known.length > 0 || left !== null;
  const archived = known.filter(({ archivedAt }) => archivedAt !== null);
  return (
    <main className={styles.page}>
      <div
        className={styles.drag}
        data-tauri-drag-region={platform.hasTrafficLights || undefined}
      />
      <div className={styles.card} data-returning={isReturning || undefined}>
        <header className={styles.header}>
          <h1>
            <Lockup size={52} />
          </h1>
          <p className={styles.about}>
            {t('Send requests, write tests, and keep everything as files on your machine.')}
          </p>
        </header>
        {problem && (
          <div className={styles.problem}>
            <Banner kind="error">{problem}</Banner>
          </div>
        )}
        <section className={styles.try} aria-labelledby="try-now">
          <h2 id="try-now" className={styles.lead}>
            {t('Try a request now, nothing to set up')}
          </h2>
          {contributions('welcome').map(({ id, component: Part }) => (
            <Part key={id} />
          ))}
        </section>
        {isReturning && (
          <div className={styles.recent}>
            {list.length > 0 && <Listed title={t('Recent')} list={list} />}
            {left && <Unfinished contents={left} />}
            {archived.length > 0 && <Archived list={archived} />}
          </div>
        )}
        <div className={styles.other}>
          <div className={styles.actions}>
            <Button icon={Plus} onClick={() => void startCreating()}>
              {t('Create workspace')}
            </Button>
            <Button icon={FolderOpen} onClick={() => void pickAndOpen()}>
              {t('Open folder')}
            </Button>
            <Button icon={FolderInput} onClick={() => void startCreating('import')}>
              {t('Migrate from Postman…')}
            </Button>
            <Button icon={GraduationCap} onClick={() => void startCreating('playground')}>
              {t('Playground')}
            </Button>
          </div>
          <Button
            variant="ghost"
            icon={MapIcon}
            className={styles.quiet}
            onClick={() => runCommand('intro.tour')}
          >
            {t('Take a tour')}
          </Button>
          <Opening />
        </div>
      </div>
    </main>
  );
}

/** The way back to the scratch area, only when something was left there. */
function Unfinished({ contents }: { contents: ScratchContents }) {
  return (
    <div className={styles.list}>
      <div className={styles.item}>
        <button type="button" className={styles.open} onClick={() => void openScratch()}>
          <WorkspaceMark name={t('Scratch space')} look={null} />
          <span className={styles.title}>{t('Scratch space')}</span>
          <span className={styles.path}>{describeScratch(contents)}</span>
        </button>
      </div>
    </div>
  );
}

function Archived({ list }: { list: KnownWorkspace[] }) {
  const [open, setOpen] = useState(false);
  if (open) return <Listed title={t('Archived')} list={list} />;
  return (
    <Button variant="ghost" className={styles.quiet} onClick={() => setOpen(true)}>
      {t('Show {count} archived {count:workspace|workspaces}', { count: list.length })}
    </Button>
  );
}

function Listed({ title, list }: { title: string; list: KnownWorkspace[] }) {
  return (
    <section aria-label={title}>
      <h2 className={styles.heading}>{title}</h2>
      <ul className={styles.list}>
        {list.map((known) => (
          <Item key={known.id} known={known} />
        ))}
      </ul>
    </section>
  );
}

function Item({ known }: { known: KnownWorkspace }) {
  const { name, path, openedAt, starred, look, presence } = known;
  const trouble = presence === 'missing' ? t('Missing, click to locate') : troubleOf(known);
  return (
    <ContextMenu items={() => workspaceMenu(known)}>
      <li className={styles.item}>
        <button type="button" className={styles.open} onClick={() => void visit(known)}>
          <WorkspaceMark name={name} look={look} />
          <span className={styles.title}>
            <span>{name}</span>
            {starred && <Star size={12} aria-label={t('Starred')} />}
          </span>
          <PathText path={path} className={styles.path} />
          <span className={styles.when}>
            {trouble ? <span className={styles.missing}>{trouble}</span> : formatAgo(openedAt)}
          </span>
        </button>
        <IconButton
          label={t('Remove from the list without deleting files')}
          icon={X}
          size="sm"
          onClick={() => void forget(known)}
        />
      </li>
    </ContextMenu>
  );
}
