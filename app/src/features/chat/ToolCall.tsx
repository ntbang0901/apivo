import { Check, ChevronRight, X } from 'lucide-react';
import type { MouseEvent } from 'react';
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

/** Most tools answer with JSON on one line. Anything reading it would change, a long number say, stays text. */
function parsed(value: unknown): unknown {
  if (typeof value !== 'string') return value;
  try {
    const known = JSON.parse(value);
    return JSON.stringify(known) === value ? known : value;
  } catch {
    return value;
  }
}

function written(value: unknown): string {
  const known = parsed(value);
  const text = typeof known === 'string' ? known : JSON.stringify(known, null, 2);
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
  // The button at the end is for the keyboard; a mouse may press anywhere on the line.
  const toggle = (event: MouseEvent) => {
    if ((event.target as Element).closest(`.${styles.itemLink}`)) return;
    setUnfolded(id, !isOpen);
  };
  return (
    <div className={styles.tool}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: see above */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: Enter on the button also produces a click */}
      <div className={styles.toolRow} data-folds onClick={toggle}>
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
        >
          <ChevronRight size={13} data-open={isOpen || undefined} aria-hidden />
        </button>
      </div>
      {isOpen && <Details call={call} />}
    </div>
  );
}
