import { t } from '@/i18n';
import { Segmented } from '@/ui/Toggle';
import { type Choice, clashesIn, settleClashes } from './choices';
import { FileDetail } from './FileDetail';
import { FileList } from './FileList';
import styles from './PreviewStep.module.css';
import { Reading } from './Reading';
import { chooseAll, useImport } from './state';

export function PreviewStep() {
  const { plan, choices, current, reading } = useImport();
  if (!plan) return null;
  const { files, ignored, ignoredCount } = plan;
  const file = files.find(({ id }) => id === current) ?? files[0];
  const choice = file && choices[file.id];
  const isMany = files.length > 1 || ignoredCount > 0;
  const clashes = files.reduce((sum, one) => sum + clashesIn(one), 0);
  return (
    <div className={styles.step}>
      {reading && (
        <div className={styles.reading}>
          <Reading />
        </div>
      )}
      {clashes > 1 && (
        <div className={styles.clashes}>
          <span>
            {t('{count} {count:item is|items are} already in the workspace', { count: clashes })}
          </span>
          <AllClashes count={clashes} />
        </div>
      )}
      <div className={isMany ? styles.split : styles.whole}>
        {isMany && <FileList files={files} ignored={ignored} ignoredCount={ignoredCount} />}
        {file && choice && <FileDetail key={file.id} file={file} choice={choice} />}
      </div>
    </div>
  );
}

type TakeAll = 'add' | 'replace' | 'mixed';

function AllClashes({ count }: { count: number }) {
  const { plan, choices } = useImport();
  const files = plan?.files ?? [];
  const settled = (take: 'add' | 'replace') =>
    files.every((file) => {
      const choice = choices[file.id];
      return !choice || same(settleClashes(file, choice, take), choice);
    });
  const label = t('What to do with {count} existing {count:item|items}', { count });
  const value = settled('add') ? 'add' : settled('replace') ? 'replace' : 'mixed';
  return (
    <Segmented<TakeAll>
      label={label}
      value={value}
      options={[
        { value: 'add', label: t('Duplicate all') },
        { value: 'replace', label: t('Replace all') },
      ]}
      onChange={(take) => {
        if (take !== 'mixed') chooseAll((file, choice) => settleClashes(file, choice, take));
      }}
    />
  );
}

const same = (a: Choice, b: Choice) =>
  String([a.collections, a.environments]) === String([b.collections, b.environments]);
