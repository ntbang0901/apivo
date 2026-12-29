import { ExternalLink, FolderOpen, FolderSearch, ListX, Star, StarOff } from 'lucide-react';
import { type ReactNode, useEffect } from 'react';
import type { KnownWorkspace } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { platform } from '@/platform';
import { loadDetails, useDetails } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { WorkspaceMark } from './WorkspaceMark';
import styles from './WorkspacePreview.module.css';
import { forget, isCurrent, locate, setStar } from './workspaceActions';

/** Skimming fast through the list does not read every folder. */
const PAUSE = 120;

interface Props {
  known: KnownWorkspace;
  onOpen: (apart: boolean) => void;
  /** The left arrow takes the user back to the search box. */
  onBack: () => void;
  /** What was just chosen needs the window visible, so this panel has to close. */
  onLeave: () => void;
}

export function WorkspacePreview({ known, onOpen, onBack, onLeave }: Props) {
  const { id, name, path, look, openedAt, starred, presence, branch } = known;
  const details = useDetails((state) => state[id]);
  const isMissing = presence === 'missing';
  const isBroken = presence === 'broken';
  const isWhole = !isMissing && !isBroken;
  useEffect(() => {
    if (!isWhole) return;
    const timer = setTimeout(() => void loadDetails(id), PAUSE);
    return () => clearTimeout(timer);
  }, [id, isWhole]);
  const number = (key: 'collections' | 'requests' | 'environments' | 'changes') => {
    if (details === undefined) return '…';
    const value = details?.[key] ?? null;
    return value === null ? '—' : formatNumber(value);
  };
  return (
    <section
      className={styles.preview}
      aria-label={t('Preview of {name}', { name })}
      onKeyDown={(event) => {
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        const buttons = [...event.currentTarget.querySelectorAll('button')];
        const index = buttons.indexOf(event.target as HTMLButtonElement);
        if (event.key === 'ArrowLeft') onBack();
        else if (step) buttons.at((index + step) % buttons.length)?.focus();
        else return;
        event.preventDefault();
      }}
    >
      <header className={styles.header}>
        <WorkspaceMark name={name} look={look} size="md" />
        <h3 className={styles.name}>{name}</h3>
      </header>
      <p className={`mono selectable ${styles.path}`}>{path}</p>
      {isMissing && (
        <p className={styles.missing}>
          {t('This folder is missing. It may have been moved, renamed or deleted.')}
        </p>
      )}
      {isBroken && (
        <p className={styles.missing}>
          {t(
            "It can't be opened because the {manifest} file is broken. Fix that file, then open it again.",
          )}
        </p>
      )}
      {isWhole && (
        <dl className={styles.facts}>
          <Fact name={t('Last used')}>{formatAgo(openedAt)}</Fact>
          <Fact name={t('Collections')}>{number('collections')}</Fact>
          <Fact name={t('Requests')}>{number('requests')}</Fact>
          <Fact name={t('Environments')}>{number('environments')}</Fact>
          {branch && <Fact name={t('Git branch')}>{branch}</Fact>}
          {branch && <Fact name={t('Uncommitted files')}>{number('changes')}</Fact>}
        </dl>
      )}
      <div className={styles.actions}>
        {isMissing ? (
          <>
            <Button
              icon={FolderSearch}
              onClick={() => {
                onLeave();
                void locate(known);
              }}
            >
              {t('Locate folder…')}
            </Button>
            <Button icon={ListX} onClick={() => void forget(known)}>
              {t('Remove from list')}
            </Button>
          </>
        ) : (
          <>
            {!isCurrent(known) && (
              <Button variant="primary" onClick={() => onOpen(false)}>
                {t('Open')}
              </Button>
            )}
            {isWhole && platform.openWindow && (
              <Button icon={ExternalLink} onClick={() => onOpen(true)}>
                {t('Open in new window')}
              </Button>
            )}
            <Button icon={FolderOpen} onClick={() => void platform.reveal(path)}>
              {t('Show in folder')}
            </Button>
          </>
        )}
        <Button icon={starred ? StarOff : Star} onClick={() => void setStar(known, !starred)}>
          {starred ? t('Unstar') : t('Star')}
        </Button>
      </div>
    </section>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}
