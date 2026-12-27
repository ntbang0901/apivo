import type { BodyDoc, Doc, Field, PartDoc } from '@/engine/api';
import { t } from '@/i18n';
import { kindLabel } from '@/shell/kinds';
import { MethodLabel } from '@/ui/Labels';
import { Markdown } from '@/ui/Markdown';
import { AUTH_KINDS } from './authKinds';
import styles from './DocSummary.module.css';
import { ReadRow, ReadTable } from './ReadTable';

/** Nội dung của một phần tử để đọc lướt, bỏ qua mọi mục đang trống. */
export function DocSummary({ doc }: { doc: Doc }) {
  const { description } = doc;
  const auth = 'auth' in doc ? doc.auth : null;
  return (
    <div className={styles.summary}>
      {'url' in doc && (
        <p className={styles.address}>
          <MethodLabel method={doc.kind === 'request' ? doc.method : kindLabel(doc.kind)} />
          <span className="mono selectable">{doc.url || t('Chưa có URL')}</span>
        </p>
      )}
      {description && <Markdown source={description} />}
      {auth && (
        <p>
          {auth.type === 'none'
            ? t('Không xác thực')
            : t('Xác thực: {kind}', {
                kind: AUTH_KINDS.find(({ type }) => type === auth.type)?.name() ?? auth.type,
              })}
        </p>
      )}
      {'params' in doc && <Fields title="Params" fields={doc.params} />}
      {'headers' in doc && <Fields title="Headers" fields={doc.headers} />}
      {doc.kind === 'request' && <Body body={doc.body} />}
      {'variables' in doc && doc.variables.length > 0 && (
        <ReadTable bare title={t('Biến')}>
          {doc.variables.map(({ name, value, secret, enabled }) => (
            <ReadRow
              key={name}
              name={name}
              value={secret ? t('Bí mật') : textOf(value)}
              dim={!enabled}
            />
          ))}
        </ReadTable>
      )}
      {'scripts' in doc && (
        <>
          <Code title={t('Script chạy trước khi gửi')} text={doc.scripts.beforeRequest} />
          <Code title={t('Script chạy sau khi có response')} text={doc.scripts.afterResponse} />
        </>
      )}
      {doc.kind === 'request' && doc.examples.length > 0 && (
        <p>{t('{count} ví dụ response', { count: doc.examples.length })}</p>
      )}
      {isEmpty(doc) && <p className={styles.none}>{t('Chưa có nội dung gì')}</p>}
    </div>
  );
}

const textOf = (value: unknown) =>
  typeof value === 'string' ? value : value === null ? '' : JSON.stringify(value);

function isEmpty(doc: Doc): boolean {
  if ('url' in doc || doc.description) return false;
  if ('variables' in doc && doc.variables.length) return false;
  if (doc.kind === 'environment' || doc.kind === 'mock') return true;
  if (doc.kind === 'dataset') return !doc.sources?.length && !doc.views?.length;
  const { auth, headers, scripts } = doc;
  return !auth && !headers.length && !scripts.beforeRequest && !scripts.afterResponse;
}

function Fields({ title, fields }: { title: string; fields: Field[] }) {
  if (!fields.length) return null;
  return (
    <ReadTable bare title={title}>
      {fields.map(({ name, value, enabled }, index) => (
        <ReadRow key={index} name={name} value={value ?? ''} dim={!enabled} />
      ))}
    </ReadTable>
  );
}

const partAsField = ({ name, type, value, files, description, enabled }: PartDoc): Field => ({
  name,
  value: type === 'file' ? files.join(', ') : value,
  description,
  enabled,
});

function Body({ body }: { body: BodyDoc }) {
  const { type, text, query, variables, form, parts, file } = body;
  if (type === 'none') return null;
  if (type === 'form') return <Fields title="Body" fields={form} />;
  if (type === 'multipart') return <Fields title="Body" fields={parts.map(partAsField)} />;
  if (type === 'file') return <Code title="Body" text={file} />;
  if (type !== 'graphql') return <Code title="Body" text={text} />;
  return (
    <>
      <Code title="Body" text={query} />
      <Code title={t('Biến của GraphQL')} text={variables} />
    </>
  );
}

function Code({ title, text }: { title: string; text: string }) {
  if (!text.trim()) return null;
  return (
    <section aria-label={title}>
      <h3 className={styles.title}>{title}</h3>
      <pre className={`${styles.code} mono selectable`}>{text}</pre>
    </section>
  );
}
