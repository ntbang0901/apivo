import type { EditorView } from '@codemirror/view';
import { type ReactNode, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { PayloadKind, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { useFormatting } from '../formatting';
import { FormatButton } from '../formatting/FormatButton';
import { useLoaded } from '../useLoaded';
import { languageOfPayload, payloadOptions } from './kinds';
import styles from './Payload.module.css';
import { isBinary } from './payload';

export interface PayloadValue {
  type: PayloadKind;
  text: string;
}

interface Props {
  /** ID of the item being edited, for the format key. */
  id: string;
  label: string;
  kinds: readonly PayloadKind[];
  value: PayloadValue;
  onChange: (value: PayloadValue) => void;
  variables?: VisibleVariable[];
  /** Address of this text in the document, so a search result opens at the right line. */
  place?: string;
  /** A button at the end of the bar, for example send message. */
  actions?: ReactNode;
}

/** Waits for typing to pause before checking. */
const PAUSE = 400;

/** The error in the message being edited, `null` when nothing is found. */
function useProblem(type: PayloadKind, text: string): string | null {
  // Bytes are only known after variables are substituted.
  const isChecked =
    Boolean(text.trim()) &&
    (type === 'json' || type === 'xml' || (isBinary(type) && !text.includes('{{')));
  const { value, problem } = useLoaded(
    isChecked ? `${type}\n${text}` : null,
    async () => {
      if (type === 'json' || type === 'xml') {
        await call('text.format', { text, kind: type, indent: '  ' });
      } else await call('text.encode', { kind: type, text });
      return true;
    },
    PAUSE,
  );
  // Keeps the old sentence while checking again, so the bar does not flash on every key.
  const last = useRef<{ type: PayloadKind; problem: string | null } | null>(null);
  if (value !== null || problem !== null) last.current = { type, problem };
  return isChecked && last.current?.type === type ? last.current.problem : null;
}

/** The editor of one message: choose the type, type the content, see errors at once. */
export function PayloadEditor(props: Props) {
  const { id, label, kinds, value, onChange, variables, place, actions } = props;
  const { type, text } = value;
  const view = useRef<EditorView | null>(null);
  const format = type === 'json' || type === 'xml' || type === 'html' ? type : null;
  useFormatting(id, view, format);
  const problem = useProblem(type, text);
  return (
    <div className={styles.payload}>
      <div className={styles.bar}>
        <Select
          size="sm"
          plain
          label={t('Content type')}
          value={type}
          options={payloadOptions(kinds)}
          onChange={(type) => onChange({ type, text })}
        />
        {format && <FormatButton id={id} />}
        <div className={styles.end}>{actions}</div>
      </div>
      <CodeEditor
        ref={view}
        label={label}
        value={text}
        language={languageOfPayload(type)}
        stateKey={`payload ${id}`}
        place={place}
        {...(variables ? { variables } : {})}
        onChange={(text) => onChange({ type, text })}
        className={styles.text}
      />
      {problem && (
        <Banner kind="warn">
          {isBinary(type)
            ? t("Can't send yet. {problem}", { problem })
            : t("{kind} isn't valid. {problem}. It is still sent exactly as typed.", {
                kind: type.toUpperCase(),
                problem,
              })}
        </Banner>
      )}
    </div>
  );
}
