import { Copy, FolderOpen, Info, Save, SquarePen } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Commit, ItemFacts } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { ItemIcon } from '@/shell/ItemIcon';
import { save } from '@/shell/saving';
import { useDocs } from '@/state/docs';
import { openItem, type TabData } from '@/state/tabs';
import { GLOBALS, isItem, nameOf, pathTo, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner, EmptyState } from '@/ui/Notice';
import { useFacts } from './facts';
import styles from './InfoPanel.module.css';
import { Received } from './Received';
import { UsedBy } from './UsedBy';

/** The side panel: where the open item lives, whose it is, and what it inherits from its parents. */
export function InfoPanel({ tab: { id } }: { tab: TabData }) {
  const node = useTree(({ nodes }) => nodes[id]);
  const isOpen = useDocs(({ docs }) => id in docs);
  if (node) {
    return (
      <>
        <Place id={id} />
        <OnDisk id={id} />
        {(isItem(node.kind) || node.kind === 'folder') && <Received id={id} />}
        {node.kind === 'environment' && id !== GLOBALS && <UsedBy id={id} />}
      </>
    );
  }
  return (
    <>
      <Received id={id} />
      <EmptyState
        icon={Info}
        title={t('Not saved to a file yet')}
        actions={
          isOpen && (
            <Button icon={Save} onClick={() => void save(id)}>
              {t('Save')}
            </Button>
          )
        }
      >
        {t('Once saved, its path, creation date and change history show up here.')}
      </EmptyState>
    </>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className={styles.group}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}

/** From the collection down to here; clicking a level opens it. */
function Place({ id }: { id: string }) {
  const nodes = useTree((state) => state.nodes);
  const path = pathTo(id, nodes);
  return (
    <Group title={t('Location')}>
      <ol className={styles.path}>
        {path.map((node, depth) => (
          <li key={node.id} style={{ paddingLeft: depth * 14 }}>
            <button
              type="button"
              className={styles.level}
              aria-current={node.id === id || undefined}
              onClick={() => openItem(node.id)}
            >
              <ItemIcon node={node} />
              <span>{nameOf(node)}</span>
            </button>
          </li>
        ))}
      </ol>
    </Group>
  );
}

function OnDisk({ id }: { id: string }) {
  const { facts, problem } = useFacts(id);
  if (problem) return <Banner kind="warn">{problem}</Banner>;
  if (!facts) return null;
  return (
    <>
      <Group title="File">
        <dl className={styles.facts}>
          <Fact name={t('Path')} copy={facts.path} copyLabel={t('Copy path')} mono>
            {facts.inside}
          </Fact>
          <Fact name="ID" copy={id} copyLabel={t('Copy ID')} mono>
            {id}
          </Fact>
          <Fact name={t('Size')}>{formatBytes(facts.size)}</Fact>
          <Fact name={t('Created')}>{when(createdAt(facts))}</Fact>
          <Fact name={t('Modified')}>{when(facts.modified)}</Fact>
        </dl>
        <div className={styles.actions}>
          <Button
            size="sm"
            icon={SquarePen}
            onClick={() =>
              void attempt(t("Couldn't open the file"), () => call('item.edit', { id }))
            }
          >
            {t('Open in text editor')}
          </Button>
          <Button
            size="sm"
            icon={FolderOpen}
            onClick={() =>
              void attempt(t("Couldn't open the folder"), () => platform.reveal(facts.path))
            }
          >
            {t('Show in folder')}
          </Button>
        </div>
      </Group>
      <History facts={facts} />
    </>
  );
}

/** A file copied from another machine has the copy date on disk. Git remembers the real creation date. */
const createdAt = ({ git, created }: ItemFacts) =>
  git.state === 'tracked' ? Math.min(git.created.at, created ?? Number.POSITIVE_INFINITY) : created;

function History({ facts: { git } }: { facts: ItemFacts }) {
  if (git.state === 'outside') return null;
  if (git.state !== 'tracked') {
    return (
      <Group title="Git">
        <p className={styles.note}>
          {git.state === 'new'
            ? t('This file has never been committed.')
            : t(
                "Couldn't ask Git about this file. Git may not be installed, or it took too long to answer.",
              )}
        </p>
      </Group>
    );
  }
  const { created, changed, commits } = git;
  return (
    <Group title="Git">
      <dl className={styles.facts}>
        <Fact name={t('Commits')}>{formatNumber(commits)}</Fact>
        <Fact name={t('Last change')}>
          <CommitLine commit={changed} />
        </Fact>
        {commits > 1 && (
          <Fact name={t('Added by')}>
            <CommitLine commit={created} />
          </Fact>
        )}
      </dl>
    </Group>
  );
}

function CommitLine({ commit: { id, at, author, title } }: { commit: Commit }) {
  return (
    <>
      <span className={styles.commit}>{title}</span>
      <span className={styles.note}>
        {author}, {when(at)} <span className="mono">{id.slice(0, 7)}</span>
      </span>
    </>
  );
}

const when = (at: number | null) =>
  at === null ? t('Unknown') : formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

interface FactProps {
  name: string;
  copy?: string;
  copyLabel?: string;
  mono?: boolean;
  children: ReactNode;
}

function Fact({ name, copy, copyLabel, mono = false, children }: FactProps) {
  return (
    <div className={styles.fact}>
      <dt>{name}</dt>
      <dd className={mono ? 'mono selectable' : 'selectable'}>{children}</dd>
      {copy && copyLabel && (
        <IconButton label={copyLabel} icon={Copy} size="sm" onClick={() => void copyText(copy)} />
      )}
    </div>
  );
}
