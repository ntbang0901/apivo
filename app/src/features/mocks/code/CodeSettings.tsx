import { FileCode2 } from 'lucide-react';
import type { MockDoc } from '@/engine/api';
import { t } from '@/i18n';
import { nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import styles from '../editor/Settings.module.css';
import { toCode } from '../toCode';

/** Phần ruột bỏ qua chữ nó không hiểu và lấy mức sẵn có, nên phải nói ngay ở đây. */
const isSize = (text: string | null | undefined) =>
  !text || /^\s*(unlimited|\d+\s*(b|kb|mb|gb)?)\s*$/i.test(text);

/** Nguồn gọi theo tên. Trong workspace nó được ghi bằng ID, thứ không đáng hiện ra. */
function sourceName({ kind, ref }: NonNullable<MockDoc['from']>): string | null {
  if (!ref) return null;
  const node = nodeOf(ref);
  if (node) return nameOf(node);
  const inWorkspace = kind === 'collection' || kind === 'dataset';
  // Không còn trong cây mà cũng không phải đường dẫn file.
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

/** Đổi sang code để mock nhớ được dữ liệu hay tính theo lời gọi tới. */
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
