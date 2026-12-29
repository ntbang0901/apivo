import type { EditorView } from '@codemirror/view';
import { CheckCheck, ListPlus, RotateCw, Sparkles } from 'lucide-react';
import { useRef } from 'react';
import type { GrpcDefinitionView } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { FormatButton } from '../../parts/formatting/FormatButton';
import { isStreaming, useCalls } from '../calls';
import { methodsOf, readDefinition, useDefinitions } from '../definitions';
import { useShape } from '../proto/shape';
import { chooseMessage, composedMessages, keepCaret, say } from '../sending';
import { ComposedList } from './ComposedList';
import { JsonMessage } from './JsonMessage';
import styles from './Message.module.css';
import { fillSample, setMessage } from './sample';

/** What will be sent: one message for a unary call, a list for a client stream. */
export function MessageSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  const variables = useVariables(useParent(id));
  const definition = useDefinitions((all) => all[id]);
  const view = definition?.view;
  const method = methodsOf(view).find((one) => one.path === doc?.method);
  const shape = useShape(view?.key, method?.input);
  const running = useCalls((state) => state.running[id]);
  const chosen = useCalls((state) => state.chosen[id] ?? 0);
  const arranged = useCalls((state) => state.arranged[id] ?? 0);
  const editor = useRef<EditorView | null>(null);
  if (!doc) return null;
  const { messages } = doc;
  const kind = method?.kind ?? null;
  const several = isStreaming(kind) || (kind === null && messages.length > 1);
  const index = several ? Math.min(chosen, Math.max(0, messages.length - 1)) : 0;
  const add = () => {
    const before = messages.length ? messages : [{ name: '', text: '' }];
    editDoc<'grpc'>(id, { messages: [...before, { name: '', text: '' }] });
    chooseMessage(id, before.length);
  };
  return (
    <div className={styles.section}>
      <div className={styles.bar}>
        <span className={method ? styles.type : styles.hint} title={method?.input}>
          {method ? method.input : whyNoType(doc.method, view)}
        </span>
        {doc.method && !view?.services.length && (
          <Button
            size="sm"
            variant="ghost"
            icon={RotateCw}
            disabled={definition?.loading}
            onClick={() => void readDefinition(id, { ask: true })}
          >
            {t('Load the definition')}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          icon={Sparkles}
          disabled={!method}
          onClick={() => method && void fillSample(id, method, true)}
        >
          {t('Sample message')}
        </Button>
        <FormatButton id={id} />
        {several && (
          <Button size="sm" variant="ghost" icon={ListPlus} onClick={add}>
            {t('Add message')}
          </Button>
        )}
        {several && running?.canSend && messages.length > 1 && (
          <Button
            size="sm"
            variant="ghost"
            icon={CheckCheck}
            onMouseDown={keepCaret}
            onClick={() => void say(id, composedMessages(id))}
          >
            {t('Send all messages')}
          </Button>
        )}
      </div>
      <div className={styles.body}>
        {several && messages.length > 0 && <ComposedList id={id} chosen={index} />}
        <div className={styles.editor}>
          <JsonMessage
            key={`${index}/${arranged}`}
            id={id}
            index={index}
            arranged={arranged}
            text={messages[index]?.text ?? ''}
            onChange={(text) => setMessage(id, index, { text })}
            variables={variables}
            shape={shape}
            view={editor}
          />
        </div>
      </div>
      {!several && messages.length > 1 && (
        <p className={styles.note}>
          {t('{count} more {count:message|messages}, used only by streams', {
            count: formatNumber(messages.length - 1),
          })}
        </p>
      )}
    </div>
  );
}

function whyNoType(method: string, view: GrpcDefinitionView | null | undefined): string {
  if (!method) return t('Choose a method to know the message type');
  if (view?.services.length) return t('The definition has no such method');
  return view?.error ? sentence(view.error) : t('The message type of this method is not known yet');
}
