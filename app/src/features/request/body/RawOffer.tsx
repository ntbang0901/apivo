import { Braces, X } from 'lucide-react';
import type { Field, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { docOf, editDoc, useDoc } from '@/state/docs';
import { useMemory } from '@/state/memory';
import { reveal } from '@/state/reveal';
import { Button, IconButton } from '@/ui/Button';
import { undoable } from '../../parts/undo';
import { jsonInKey } from './jsonInKey';
import styles from './RawOffer.module.css';

const NONE: string[] = [];

const isType = (header: Field) => header.name.trim().toLowerCase() === 'content-type';

const asJson = (header: Field): Field =>
  isType(header) ? { ...header, value: 'application/json' } : header;

/**
 * Restores the body type, table and `Content-Type`. Text edited and headers added after switching stay: the
 * undo button lingers after many other actions.
 */
function takeBack(now: RequestDoc, old: RequestDoc, written: string): Partial<RequestDoc> {
  const { type, form, parts, text } = old.body;
  const rows = type === 'form' ? { form } : { parts };
  const before = old.headers.filter(isType);
  return {
    body: { ...now.body, ...rows, type, text: now.body.text === written ? text : now.body.text },
    headers: now.headers.map((header) => {
      const was = before.find(({ name }) => name === header.name);
      return was && header.value === 'application/json' ? { ...header, value: was.value } : header;
    }),
  };
}

/** The hint under the table when a name cell holds a whole JSON block, with a button to switch to raw. */
export function RawOffer({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const [refused, setRefused] = useMemory<string[]>('kept as form', NONE);
  const text = doc && jsonInKey(doc.body);
  if (!doc || !text || refused.includes(id)) return null;

  const change = () => {
    const { body, headers } = doc;
    const rest: Partial<RequestDoc['body']> = body.type === 'form' ? { form: [] } : { parts: [] };
    editDoc<'request'>(id, {
      body: { ...body, ...rest, type: 'json', text },
      headers: headers.map(asJson),
    });
    reveal({ id, pointer: '/body/text', from: 0, to: 0, focus: true });
    undoable(t('Switched to raw JSON'), () => {
      if (docOf(id)) editDoc<'request'>(id, (now) => takeBack(now, doc, text));
    });
  };
  const refuse = () => {
    setRefused([...refused, id]);
    // The hint disappears with the pressed button, so focus returns to the cell it talked about.
    const { type, form, parts } = doc.body;
    const at = (type === 'form' ? form : parts).findIndex(({ name }) => name === text);
    const list = type === 'form' ? 'form' : 'parts';
    reveal({ id, pointer: `/body/${list}/${at}/name`, from: 0, to: 0, focus: true });
  };
  return (
    <div className={styles.offer} role="status">
      <Braces size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      <span>{t('The Key cell holds a whole JSON block.')}</span>
      <Button size="sm" variant="ghost" className={styles.change} onClick={change}>
        {t('Switch to raw JSON')}
      </Button>
      <IconButton
        label={t("Don't suggest this for this request")}
        icon={X}
        size="sm"
        onClick={refuse}
      />
    </div>
  );
}
