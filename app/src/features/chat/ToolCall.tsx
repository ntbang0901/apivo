import { Check, ChevronRight, X } from 'lucide-react';
import { CompareView } from '@/editor/CompareView';
import type { ToolLine } from '@/engine/api';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { Spinner } from '@/ui/Spinner';
import { visible } from '@/ui/visible';
import styles from './chat.module.css';
import { setUnfolded, useChat } from './store';
import { commandOf, itemOf, toolWords } from './words';

/** A result can be the size of a response; the start of it says what happened. */
const MOST = 4000;

function written(value: unknown): string {
  const text = typeof value === 'string' ? value : JSON.stringify(value, null, 2);
  return visible(text.length > MOST ? `${text.slice(0, MOST)}\n…` : text);
}

/** What an agent would change or did change, as far as it told. */
export function Diffs({ call }: { call: ToolLine }) {
  return call.content?.map(
    (one, at) =>
      one.type === 'diff' && (
        <figure key={at} className={styles.diff}>
          <figcaption className="mono selectable">{visible(one.path)}</figcaption>
          <div className={styles.compare}>
            <CompareView
              left={{ title: t('Before'), text: visible(one.before ?? '') }}
              right={{ title: t('After'), text: visible(one.after) }}
              layout="lines"
            />
          </div>
        </figure>
      ),
  );
}

function Details({ call }: { call: ToolLine }) {
  const command = commandOf(call);
  const said = call.content?.filter((one) => one.type === 'text') ?? [];
  return (
    <div className={styles.details}>
      {call.locations?.map((path) => (
        <code key={path} className="selectable">
          {visible(path)}
        </code>
      ))}
      {command ? (
        <pre className="selectable">{visible(command)}</pre>
      ) : (
        call.input !== undefined && (
          <>
            <span className={styles.note}>{t('Given')}</span>
            <pre className="selectable">{written(call.input)}</pre>
          </>
        )
      )}
      <Diffs call={call} />
      {(said.length > 0 || call.output !== undefined) && (
        <>
          <span className={styles.note}>{t('Result')}</span>
          <pre className="selectable">
            {said.length ? written(said.map((one) => one.text).join('\n')) : written(call.output)}
          </pre>
        </>
      )}
    </div>
  );
}

function State({ status }: { status: string | undefined }) {
  if (status === 'completed') {
    return <Check size={13} className={styles.done} role="img" aria-label={t('Done')} />;
  }
  if (status === 'failed') {
    return <X size={13} className={styles.failed} role="img" aria-label={t('Failed')} />;
  }
  // The agent may end its turn without saying how a call went.
  return status ? <Spinner size={12} instant /> : <span className={styles.unknown} />;
}

export function ToolCall({ call, id }: { call: ToolLine; id: string }) {
  const isOpen = useChat(({ unfolded }) => unfolded[id] ?? false);
  const item = itemOf(call);
  const node = useTree(({ nodes }) => (item ? nodes[item] : undefined));
  const words = toolWords(call);
  const name = node && namedOr(node.name);
  return (
    <div className={styles.tool}>
      <div className={styles.toolRow}>
        <State status={call.status} />
        <span className={styles.toolName} title={words}>
          {words}
        </span>
        {node && (
          <button
            type="button"
            className={styles.itemLink}
            title={name}
            onClick={() => openItem(node.id)}
          >
            {name}
          </button>
        )}
        <button
          type="button"
          className={styles.expand}
          aria-expanded={isOpen}
          aria-label={t('Details of {name}', { name: name ? `${words} ${name}` : words })}
          onClick={() => setUnfolded(id, !isOpen)}
        >
          <ChevronRight size={13} data-open={isOpen || undefined} aria-hidden />
        </button>
      </div>
      {isOpen && <Details call={call} />}
    </div>
  );
}
