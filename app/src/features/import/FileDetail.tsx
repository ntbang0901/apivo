import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Clash, ImportFile, Take, TakeGlobals } from '@/engine/api';
import { OptionFields } from '@/features/parts/OptionFields';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { Badge } from '@/ui/Labels';
import { Spinner } from '@/ui/Spinner';
import { Checkbox, Segmented } from '@/ui/Toggle';
import { type Choice, describeCounts } from './choices';
import { DotenvFields } from './DotenvFields';
import styles from './FileDetail.module.css';
import { FileNotes } from './FileNotes';
import { Outline } from './Outline';
import { optionTexts } from './optionTexts';
import { PlaceChoice } from './PlaceChoice';
import { Problem } from './Problem';
import { choose, setOption, useImport } from './state';

interface Props {
  file: ImportFile;
  choice: Choice;
}

export function FileDetail({ file, choice }: Props) {
  const { id, collections, environments, requests, globals, options, notes, unlisted } = file;
  const change = (some: Partial<Choice>) => choose(id, some);
  const isRereading = useImport(({ rereading }) => rereading === id);
  const isMany = collections.length + environments.length > 1;
  const take = (list: 'collections' | 'environments', index: number) => (next: Take) =>
    change({ [list]: choice[list].with(index, next) });
  return (
    <div data-scroll className={styles.detail}>
      <header className={styles.head}>
        <h3 className={styles.title}>{file.name || t('Chữ vừa dán')}</h3>
        {file.formatName && <Badge>{file.formatName}</Badge>}
      </header>
      {file.error ? (
        <Problem problem={file.error} />
      ) : (
        <p className={styles.counts}>{describeCounts(file.counts) || t('Không có gì để nhập')}</p>
      )}
      {file.coveredBy && (
        <p className={styles.counts}>
          {t(
            'Mọi biến trong file này đã có trong collection {name}, nên app không đặt sẵn là nhập thêm. Tích file này nếu bạn vẫn muốn có môi trường.',
            { name: file.coveredBy },
          )}
        </p>
      )}
      {notes.length > 0 && (
        <Section title={t('{count} chỗ cần xem lại', { count: notes.length + unlisted })} icon>
          <FileNotes notes={notes} unlisted={unlisted} />
        </Section>
      )}
      {(collections.length > 0 || requests.length > 0) && (
        <PlaceChoice
          choice={choice}
          hasRequests={requests.length > 0}
          hasCollections={collections.length > 0}
          onChange={change}
        />
      )}
      {options.length > 0 && (
        <Section title={t('Cách đọc file này')} aside={isRereading && <Rereading />}>
          <OptionFields
            specs={options}
            texts={optionTexts}
            values={file.chosen}
            onChange={(option, value) => void setOption(file, option, value)}
          />
        </Section>
      )}
      {collections.map(({ name, clash, outline, more }, index) => (
        <Found
          key={index}
          name={name}
          kind="Collection"
          clash={choice.place ? null : clash}
          take={choice.collections[index] ?? 'skip'}
          canSkip={isMany}
          onTake={take('collections', index)}
        >
          <Outline nodes={outline} more={more} isOpen={collections.length <= 3} />
        </Found>
      ))}
      {requests.length > 0 && (
        <Outline nodes={requests} more={file.counts.requests - requests.length} isOpen />
      )}
      {choice.dotenv ? (
        <DotenvFields
          // File khác thì không còn đang cho xem dòng nào.
          key={file.id}
          choice={choice.dotenv}
          path={file.path}
          onChange={(dotenv) => change({ dotenv })}
        />
      ) : (
        environments.map(({ name, clash, variables }, index) => (
          <Found
            key={index}
            name={name}
            kind={t('Môi trường§một cái')}
            clash={clash}
            take={choice.environments[index] ?? 'skip'}
            canSkip={isMany}
            onTake={take('environments', index)}
          >
            <Names names={variables.map((one) => one.name)} />
          </Found>
        ))
      )}
      {globals.length > 0 && (
        <Section title={t('Biến toàn cục')}>
          <GlobalsChoice
            exists={globals.filter((one) => one.exists).length}
            value={choice.globals}
            onChange={(next) => change({ globals: next })}
          />
          <Names names={globals.map((one) => one.name)} />
        </Section>
      )}
    </div>
  );
}

/** Đặc tả lớn mất vài giây, không báo gì thì tưởng là lựa chọn vừa đổi không có tác dụng. */
function Rereading() {
  return (
    <span role="status" className={styles.rereading}>
      <Spinner size={11} />
      {t('Đang đọc…')}
    </span>
  );
}

function Section({
  title,
  icon,
  aside,
  children,
}: {
  title: string;
  icon?: boolean;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className={styles.section}>
      <h4 className={styles.label}>
        {icon && <TriangleAlert size={13} aria-hidden className={styles.warn} />}
        {title}
        {aside}
      </h4>
      {children}
    </section>
  );
}

interface FoundProps {
  name: string;
  kind: string;
  clash: Clash | null;
  take: Take;
  canSkip: boolean;
  onTake: (take: Take) => void;
  children: ReactNode;
}

/** Một collection hay môi trường tìm thấy trong file, và cách xử lý khi workspace đã có nó. */
function Found({ kind, clash, take, canSkip, onTake, children, ...found }: FoundProps) {
  const name = namedOr(found.name);
  return (
    <section aria-label={name} className={styles.section}>
      <div className={styles.found}>
        {canSkip && (
          <Checkbox
            label={t('Nhập {name}', { name })}
            hideLabel
            checked={take !== 'skip'}
            onChange={(on) => onTake(on ? 'add' : 'skip')}
          />
        )}
        <h4 className={styles.name}>{name}</h4>
        <span className={styles.kind}>{kind}</span>
      </div>
      {clash && take !== 'skip' && (
        <div className={styles.clash}>
          <span>{t('Đã có “{name}” trong workspace.', { name: namedOr(clash.name) })}</span>
          <Segmented<Take>
            label={t('Khi đã có {name}', { name: namedOr(clash.name) })}
            value={take}
            options={[
              { value: 'add', label: t('Tạo bản sao') },
              { value: 'replace', label: t('Thay bản đang có') },
            ]}
            onChange={onTake}
          />
          {take === 'replace' && (
            <span className={styles.hint}>{t('Bản đang có sẽ vào thùng rác.')}</span>
          )}
        </div>
      )}
      {take !== 'skip' && children}
    </section>
  );
}

function Names({ names }: { names: string[] }) {
  if (!names.length) return <p className={styles.hint}>{t('Chưa có biến nào')}</p>;
  const shown = names.slice(0, 60);
  return (
    <p className={styles.names}>
      {shown.map((name, index) => (
        <code key={index}>{name}</code>
      ))}
      {names.length > shown.length &&
        t('và {count} biến nữa', { count: names.length - shown.length })}
    </p>
  );
}

interface GlobalsProps {
  exists: number;
  value: TakeGlobals;
  onChange: (value: TakeGlobals) => void;
}

function GlobalsChoice({ exists, value, onChange }: GlobalsProps) {
  return (
    <div className={styles.clash}>
      <Segmented<TakeGlobals>
        label={t('Cách nhập biến toàn cục')}
        value={value}
        options={[
          { value: 'missing', label: exists ? t('Chỉ thêm biến chưa có') : t('Thêm') },
          ...(exists ? [{ value: 'overwrite' as const, label: t('Ghi đè biến cùng tên') }] : []),
          { value: 'skip', label: t('Không nhập') },
        ]}
        onChange={onChange}
      />
      {exists > 0 && (
        <span className={styles.hint}>{t('{count} biến đã có', { count: exists })}</span>
      )}
    </div>
  );
}
