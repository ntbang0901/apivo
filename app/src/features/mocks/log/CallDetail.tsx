import { Eye, EyeOff, FilePlus, Send, X } from 'lucide-react';
import { useState } from 'react';
import type { Candidate, Message } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { openExample, openNewRequest } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { StatusBadge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import styles from './CallDetail.module.css';
import { isNote, noteLabel, noteText } from './kind';
import { shownPath } from './path';

interface Props {
  run: number;
  seq: number;
  onClose: () => void;
}

/** What the call received, what it returned, and why. */
export function CallDetail({ run, seq, onClose }: Props) {
  const [open, setOpen] = useState(false);
  const { value, problem } = useRefreshed(`${run} ${seq} ${open}`, () =>
    call('mock.call', { run, seq, open }),
  );
  const save = async () => {
    const made = await attempt(t("Couldn't save as an example"), () =>
      call('mock.exampleFrom', { run, seq }),
    );
    if (!made) return;
    await reloadTree();
    openExample(made.example);
  };
  const record = value?.call;
  const detail = record?.detail;
  return (
    <section className={styles.detail} aria-label={t('Call details')}>
      <header className={styles.head}>
        <code className={styles.line} title={record?.path}>
          {record &&
            (isNote(record) ? noteLabel(record) : `${record.method} ${shownPath(record.path)}`)}
        </code>
        {record && record.status > 0 && <StatusBadge status={record.status} />}
        <IconButton label={t('Close')} icon={X} size="sm" onClick={onClose} />
      </header>
      {problem && <Banner kind="error">{problem}</Banner>}
      {record && isNote(record) && (
        <pre className={`${styles.body} selectable mono`}>{noteText(record)}</pre>
      )}
      {value && record && !isNote(record) && (
        <Safe place="mock:call">
          <div className={styles.actions}>
            <Button size="sm" icon={FilePlus} onClick={() => void save()}>
              {t('Save as example')}
            </Button>
            <Button size="sm" icon={Send} onClick={() => openNewRequest(value.request)}>
              {t('Open as request')}
            </Button>
            {value.hides && (
              <Button size="sm" icon={open ? EyeOff : Eye} onClick={() => setOpen((old) => !old)}>
                {open ? t('Hide them') : t('Show hidden values')}
              </Button>
            )}
          </div>
          {record.note && <p className={styles.note}>{sentence(record.note)}</p>}
          {!detail && (
            <p className={styles.note}>
              {t('Calls came too fast at that moment, so the details were not kept.')}
            </p>
          )}
          {detail && (
            <>
              <Part title={t('Request received')} message={detail.request} />
              <Part title={t('Response sent')} message={detail.response} />
              {detail.candidates.length > 0 && <Why candidates={detail.candidates} />}
              {detail.notes.map((note) => (
                <p key={note} className={styles.note}>
                  {sentence(note)}
                </p>
              ))}
            </>
          )}
        </Safe>
      )}
    </section>
  );
}

function Part({ title, message }: { title: string; message: Message }) {
  return (
    <>
      <h4 className={styles.title}>{title}</h4>
      <dl className={`${styles.headers} selectable mono`}>
        {message.headers.map(([name, value], at) => (
          <div key={at}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {message.body ? (
        <pre className={`${styles.body} selectable mono`}>{message.body}</pre>
      ) : (
        <p className={styles.note}>{t('No body')}</p>
      )}
      {message.base64 && (
        <p className={styles.note}>{t('The body is not text, shown as base64.')}</p>
      )}
      {message.cut && (
        <p className={styles.note}>{t('The body is long, only the beginning was kept.')}</p>
      )}
    </>
  );
}

function Why({ candidates }: { candidates: Candidate[] }) {
  return (
    <>
      <h4 className={styles.title}>{t('Why this example was chosen')}</h4>
      <table className={styles.why}>
        <thead>
          <tr>
            <th>{t('Example')}</th>
            <th>{t('Score')}</th>
            <th>{t('How it differs from the call')}</th>
          </tr>
        </thead>
        <tbody>
          {candidates.map((one) => (
            <tr key={`${one.request} ${one.example}`}>
              <td>
                <ItemName name={one.name} />
                <div className="mono">{`${one.method} ${one.path}`}</div>
              </td>
              <td>{one.score ?? t('Type')}</td>
              <td>{one.why.join(', ')}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}
