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

/** Khung phải: phần tử đang mở nằm ở đâu, của ai, và nhận gì từ các cấp chứa nó. */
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
        title={t('Chưa lưu thành file')}
        actions={
          isOpen && (
            <Button icon={Save} onClick={() => void save(id)}>
              {t('Lưu')}
            </Button>
          )
        }
      >
        {t('Lưu rồi thì đường dẫn, ngày tạo và lịch sử sửa hiện ở đây.')}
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

/** Từ collection xuống tới đây, bấm vào cấp nào là mở cấp đó. */
function Place({ id }: { id: string }) {
  const nodes = useTree((state) => state.nodes);
  const path = pathTo(id, nodes);
  return (
    <Group title={t('Vị trí')}>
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
          <Fact name={t('Đường dẫn')} copy={facts.path} copyLabel={t('Chép đường dẫn')} mono>
            {facts.inside}
          </Fact>
          <Fact name="ID" copy={id} copyLabel={t('Chép ID')} mono>
            {id}
          </Fact>
          <Fact name={t('Kích thước')}>{formatBytes(facts.size)}</Fact>
          <Fact name={t('Tạo lúc')}>{when(createdAt(facts))}</Fact>
          <Fact name={t('Sửa lúc')}>{when(facts.modified)}</Fact>
        </dl>
        <div className={styles.actions}>
          <Button
            size="sm"
            icon={SquarePen}
            onClick={() => void attempt(t('Chưa mở được file'), () => call('item.edit', { id }))}
          >
            {t('Mở bằng trình soạn thảo')}
          </Button>
          <Button
            size="sm"
            icon={FolderOpen}
            onClick={() =>
              void attempt(t('Chưa mở được thư mục'), () => platform.reveal(facts.path))
            }
          >
            {t('Hiện trong thư mục')}
          </Button>
        </div>
      </Group>
      <History facts={facts} />
    </>
  );
}

/** Chép file từ máy khác về thì ngày trên đĩa là ngày chép. Git nhớ đúng ngày tạo thật. */
const createdAt = ({ git, created }: ItemFacts) =>
  git.state === 'tracked' ? Math.min(git.created.at, created ?? Number.POSITIVE_INFINITY) : created;

function History({ facts: { git } }: { facts: ItemFacts }) {
  if (git.state === 'outside') return null;
  if (git.state !== 'tracked') {
    return (
      <Group title="Git">
        <p className={styles.note}>
          {git.state === 'new'
            ? t('File này chưa được commit lần nào.')
            : t(
                'Chưa hỏi được Git về file này. Có thể máy chưa cài Git, hoặc Git trả lời quá lâu.',
              )}
        </p>
      </Group>
    );
  }
  const { created, changed, commits } = git;
  return (
    <Group title="Git">
      <dl className={styles.facts}>
        <Fact name={t('Số commit')}>{formatNumber(commits)}</Fact>
        <Fact name={t('Sửa gần nhất')}>
          <CommitLine commit={changed} />
        </Fact>
        {commits > 1 && (
          <Fact name={t('Thêm vào từ')}>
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
  at === null ? t('Không rõ') : formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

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
