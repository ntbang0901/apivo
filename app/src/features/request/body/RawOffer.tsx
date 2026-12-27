import { Braces, X } from 'lucide-react';
import type { Field, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { docOf, editDoc, useDoc } from '@/state/docs';
import { useMemory } from '@/state/memory';
import { Button, IconButton } from '@/ui/Button';
import { undoable } from '../../parts/undo';
import { jsonInKey } from './jsonInKey';
import styles from './RawOffer.module.css';

const NONE: string[] = [];

const asJson = (header: Field): Field =>
  header.name.trim().toLowerCase() === 'content-type'
    ? { ...header, value: 'application/json' }
    : header;

/** Lời nhắc dưới bảng khi ô tên đang chứa cả một khối JSON, kèm nút đổi sang raw. */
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
    undoable(t('Đã chuyển sang raw JSON'), () => {
      if (docOf(id)) editDoc<'request'>(id, { body, headers });
    });
  };
  return (
    <div className={styles.offer} role="status">
      <Braces size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      <span>{t('Ô tên đang chứa cả một khối JSON.')}</span>
      <Button size="sm" variant="ghost" className={styles.change} onClick={change}>
        {t('Chuyển sang raw JSON')}
      </Button>
      <IconButton
        label={t('Đừng nhắc cho request này')}
        icon={X}
        size="sm"
        onClick={() => setRefused([...refused, id])}
      />
    </div>
  );
}
