import { FileCode2 } from 'lucide-react';
import type { MockDoc } from '@/engine/api';
import { t } from '@/i18n';
import { nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import styles from '../editor/Settings.module.css';
import { toCode } from '../toCode';

/** The engine ignores text it does not understand and uses the default, so it has to be said here. */
const isSize = (text: string | null | undefined) =>
  !text || /^\s*(unlimited|\d+\s*(b|kb|mb|gb)?)\s*$/i.test(text);

/** A source is called by name. In the workspace it is stored by ID, which is not worth showing. */
function sourceName({ kind, ref }: NonNullable<MockDoc['from']>): string | null {
  if (!ref) return null;
  const node = nodeOf(ref);
  if (node) return nameOf(node);
  const inWorkspace = kind === 'collection' || kind === 'dataset';
  // No longer in the tree and not a file path either.
  if (inWorkspace && !/[./\\]/.test(ref)) return t('an item that was deleted');
  return ref.split('\n').join(', ');
}

export function CodeSettings({
  doc,
  change,
}: {
  doc: MockDoc;
  change: (some: Partial<MockDoc>) => void;
}) {
  const from = doc.from;
  const source = from ? sourceName(from) : null;
  return (
    <>
      <h3 className={styles.title}>{t('Code')}</h3>
      <TextField
        label={t('Largest body read up front')}
        hint={t(
          "Larger bodies leave req.body empty; the code can still read them with req.on('data'). For example 5mb, unlimited.",
        )}
        mono
        placeholder="5mb"
        error={
          isSize(doc.maxBody)
            ? null
            : t('Enter a number with a unit, like 200kb or 5mb, or unlimited')
        }
        value={doc.maxBody ?? ''}
        onChange={(maxBody) => change({ maxBody: maxBody.trim() ? maxBody : undefined })}
      />
      <Switch
        label={t('Keep separate state per session')}
        hint={t(
          'The session comes from the x-mock-session header, or else from a cookie the mock sets.',
        )}
        checked={doc.sessions ?? false}
        onChange={(sessions) => change({ sessions })}
      />
      {from && source && (
        <Switch
          label={t('Update automatically when the source changes')}
          hint={t("Generated from {source}. Code you edited isn't overwritten.", { source })}
          checked={from.sync ?? false}
          onChange={(sync) => change({ from: { ...from, sync } })}
        />
      )}
    </>
  );
}

/** Switch to code so the mock can remember data or compute from the incoming call. */
export function ToCode({ id, doc }: { id: string; doc: MockDoc }) {
  if (!doc.collection) return null;
  return (
    <section className={styles.point}>
      <h3 className={styles.title}>{t('Turn into code')}</h3>
      <p className={styles.hint}>
        {t(
          'Each endpoint becomes a piece of JavaScript that returns its example, ready for you to edit.',
        )}
      </p>
      <Button icon={FileCode2} onClick={() => void toCode(id)}>
        {t('Convert to code')}
      </Button>
    </section>
  );
}
