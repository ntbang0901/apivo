import { EditorView } from '@codemirror/view';
import { type RefObject, useMemo, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { GrpcShape, VisibleVariable } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { JsonFlawNote, useJsonFlaws } from '../../parts/body/JsonFlawNote';
import { useFormatting } from '../../parts/formatting';
import { protoCompletion } from '../proto/complete';
import { protoHover } from '../proto/hover';
import { type Mismatch, protoLint } from '../proto/lint';
import styles from './Message.module.css';

interface Props {
  id: string;
  index: number;
  arranged: number;
  text: string;
  onChange: (text: string) => void;
  variables: VisibleVariable[];
  shape: GrpcShape | null;
  view: RefObject<EditorView | null>;
}

/** The JSON editor of one message, suggesting and checking against the method's input type. */
export function JsonMessage({
  id,
  index,
  arranged,
  text,
  onChange,
  variables,
  shape,
  view,
}: Props) {
  const flaws = useJsonFlaws();
  const [mismatch, setMismatch] = useState<Mismatch | null>(null);
  useFormatting(id, view, 'json');
  const proto = useMemo(
    () => (shape ? [protoLint(shape, setMismatch), protoHover(shape, styles.card ?? '')] : []),
    [shape],
  );
  const extensions = useMemo(() => [flaws.extension, proto], [flaws.extension, proto]);
  const completions = useMemo(() => (shape ? protoCompletion(shape) : undefined), [shape]);
  return (
    <>
      <CodeEditor
        ref={view}
        label={t('Message')}
        value={text}
        onChange={onChange}
        language="json"
        variables={variables}
        completions={completions}
        extensions={extensions}
        stateKey={`${id} message ${index}/${arranged}`}
        place={`/messages/${index}/text`}
        placeholder={'{ }'}
        className={styles.code}
      />
      <JsonFlawNote found={flaws.found} view={view} />
      {shape && mismatch && <MismatchNote found={mismatch} view={view} />}
    </>
  );
}

function MismatchNote({ found, view }: { found: Mismatch; view: RefObject<EditorView | null> }) {
  const show = () => {
    view.current?.dispatch({
      selection: { anchor: found.at },
      effects: EditorView.scrollIntoView(found.at, { y: 'center' }),
    });
    view.current?.focus();
  };
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={show}>
          {t('Go to line {line}', { line: formatNumber(found.line) })}
        </Button>
      }
    >
      {found.count > 1
        ? t('{message} (and {count} more)', {
            message: found.message,
            count: formatNumber(found.count - 1),
          })
        : found.message}
    </Banner>
  );
}
