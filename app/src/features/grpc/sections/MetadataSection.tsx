import { FieldTable, type RowFlaws } from '@/editor/FieldTable';
import type { Field } from '@/engine/api';
import { PresetTools } from '@/features/parts/headerPresets/PresetTools';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import styles from './Sections.module.css';

/** Metadata sent with the call. Names are lowercased because HTTP/2 only accepts lowercase. */
export function MetadataSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  const change = (metadata: Field[]) =>
    editDoc<'grpc'>(id, {
      // An unchanged row keeps the original, since undoing a preset insert recognizes rows by that copy.
      metadata: metadata.map((row) => {
        const name = lowerName(row.name);
        return name === row.name ? row : { ...row, name };
      }),
    });
  const replace = (index: number, row: Field) => change(doc.metadata.with(index, row));
  return (
    <div className={styles.page}>
      <FieldTable
        label={t('Metadata')}
        place="/metadata"
        rows={doc.metadata}
        onChange={change}
        variables={variables}
        flawsOf={flawsOf}
        tools={
          <PresetTools
            rows={doc.metadata}
            onChange={change}
            variables={variables}
            nameAs={lowerName}
          />
        }
      />
      {doc.metadata.map((row, index) => (
        <RowNote key={index} row={row} onChange={(next) => replace(index, next)} />
      ))}
      <p className={styles.note}>
        {t('Names ending in -bin carry binary data, written as base64.')}
      </p>
    </div>
  );
}

/** Variable names are case sensitive, so they are left as is, even while unfinished. */
const lowerName = (name: string) =>
  name.replace(/\{\{.*?(?:\}\}|$)|[^{]+|\{/g, (part) =>
    part.startsWith('{{') ? part : part.toLowerCase(),
  );

/** Says why a row cannot go as written, and fixes it when the intent can be guessed. */
function RowNote({ row, onChange }: { row: Field; onChange: (row: Field) => void }) {
  if (!row.enabled) return null;
  const { name } = row;
  const value = row.value ?? '';
  if (isReserved(name)) {
    return (
      <p className={styles.note}>
        {t('{name} is set by gRPC, so this row is not sent.', { name })}
      </p>
    );
  }
  if (isOdd(name)) {
    return (
      <p className={styles.note}>
        {t(
          "Name {name} can only use unaccented letters, digits and - _ . so the call can't be made yet.",
          { name },
        )}
      </p>
    );
  }
  const binary = isBinary(name);
  if (binary ? isBase64(value) : !hasUnicode(value)) return null;
  const encoded = { ...row, name: binary ? name : `${name}-bin`, value: toBase64(value) };
  return (
    <p className={styles.note}>
      {binary
        ? t('{name} carries binary data, so the value must be base64.', { name })
        : t('{name} has non-ASCII characters, and metadata takes plain ASCII only.', { name })}
      <Button size="sm" onClick={() => onChange(encoded)}>
        {binary
          ? t('Convert this text to base64')
          : t('Change to {name} with a base64 value', { name: encoded.name })}
      </Button>
    </p>
  );
}

/** Names the engine sets itself, so a row with such a name is not sent. */
const RESERVED =
  /^(:.*|grpc-.*|content-type|te|host|connection|keep-alive|transfer-encoding|upgrade|proxy-connection)$/;

const isReserved = (name: string) => RESERVED.test(name.trim());

/** The engine only sends names made of unaccented letters, digits and these three signs. */
const isOdd = (name: string) => !name.includes('{{') && !/^[a-z0-9._-]*$/i.test(name.trim());

const isBinary = (name: string) => name.endsWith('-bin');

const hasUnicode = (value: string) => !value.includes('{{') && /[^\x20-\x7e]/.test(value);

/** Four characters are three bytes, so exactly one left over makes no byte. */
const isBase64 = (value: string) => {
  if (value.includes('{{')) return true;
  const digits = /^([A-Za-z0-9+/_-]*)={0,2}$/.exec(value.trim())?.[1];
  return digits !== undefined && digits.length % 4 !== 1;
};

const toBase64 = (text: string) => btoa(String.fromCharCode(...new TextEncoder().encode(text)));

function flawsOf({ name, value: given }: Field): RowFlaws {
  const value = given ?? '';
  const mark = (text: string, of: string) => ({ from: 0, to: of.length, text, fixed: null });
  const unsent = isReserved(name);
  const odd = !unsent && isOdd(name);
  return {
    unsent,
    name: unsent
      ? mark(t('gRPC sets this name itself, this row is not sent.'), name)
      : odd
        ? mark(t('Metadata names can only use unaccented letters, digits and - _ .'), name)
        : null,
    value:
      !unsent && !odd && !isBinary(name) && hasUnicode(value)
        ? mark(
            t('Metadata values must be plain ASCII. For other data, use a name ending in -bin.'),
            value,
          )
        : null,
  };
}
