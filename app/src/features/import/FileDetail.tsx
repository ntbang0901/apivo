import { TriangleAlert } from 'lucide-react';
import { type ReactNode, useEffect } from 'react';
import type { Clash, ImportFile, Take, TakeGlobals } from '@/engine/api';
import { call } from '@/engine/client';
import { OptionFields } from '@/features/parts/OptionFields';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { Badge } from '@/ui/Labels';
import { BusyLine } from '@/ui/Spinner';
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
  const linked = useLinked(file, choice);
  const chooseUpdate = (isChosen: boolean) =>
    change({ update: isChosen ? (collections[0]?.clash?.id ?? '') : '' });
  return (
    <div data-scroll className={styles.detail}>
      <header className={styles.head}>
        <h3 className={styles.title}>{file.name || t('Pasted text')}</h3>
        {file.formatName && <Badge>{file.formatName}</Badge>}
      </header>
      {file.error ? (
        <Problem problem={file.error} />
      ) : (
        <p className={styles.counts}>{describeCounts(file.counts) || t('Nothing to import')}</p>
      )}
      {file.coveredBy && (
        <p className={styles.counts}>
          {t(
            'Every variable in this file is already in the collection {name}, so it is not selected. Tick the file if you still want the environment.',
            { name: file.coveredBy },
          )}
        </p>
      )}
      {notes.length > 0 && (
        <Section
          title={t('{count} {count:item|items} to review', { count: notes.length + unlisted })}
          icon
        >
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
        <Section title={t('How to read this file')} aside={isRereading && <Rereading />}>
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
          {...(index === 0 &&
            linked && { update: { isChosen: Boolean(choice.update), choose: chooseUpdate } })}
        >
          <Outline nodes={outline} more={more} isOpen={collections.length <= 3} />
        </Found>
      ))}
      {requests.length > 0 && (
        <Outline nodes={requests} more={file.counts.requests - requests.length} isOpen />
      )}
      {choice.dotenv ? (
        <DotenvFields
          // Another file has no row being shown.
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
            kind={t('Environment')}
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
        <Section title={t('Globals')}>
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

/**
 * Whether the collection this specification file would clash with is linked to a specification, so
 * it can be updated instead. Offered first, once.
 */
function useLinked(file: ImportFile, choice: Choice): boolean {
  const isSpec = file.format === 'openapi' || file.format === 'swagger';
  const existing = isSpec && file.path ? file.collections[0]?.clash?.id : undefined;
  const { value } = useLoaded(existing ?? null, () =>
    call('spec.state', { collection: existing ?? '' }),
  );
  const isLinked = Boolean(existing && value?.source);
  useEffect(() => {
    if (isLinked && existing && choice.update === undefined) {
      choose(file.id, { update: existing });
    }
  }, [isLinked, existing, choice.update, file.id]);
  return isLinked;
}

/** A large spec takes a few seconds; with no sign it looks like the changed option had no effect. */
function Rereading() {
  return (
    <BusyLine size={11} className={styles.rereading}>
      {t('Reading…')}
    </BusyLine>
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
  /** Present when the existing one can be updated from this file. */
  update?: { isChosen: boolean; choose: (isChosen: boolean) => void };
  children: ReactNode;
}

/** A collection or environment found in the file, and what to do when the workspace already has it. */
function Found({ kind, clash, take, canSkip, onTake, update, children, ...found }: FoundProps) {
  const name = namedOr(found.name);
  return (
    <section aria-label={name} className={styles.section}>
      <div className={styles.found}>
        {canSkip && (
          <Checkbox
            label={t('Import {name}', { name })}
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
          <span>{t('“{name}” is already in the workspace.', { name: namedOr(clash.name) })}</span>
          <Segmented<Take | 'update'>
            label={t('When {name} already exists', { name: namedOr(clash.name) })}
            value={update?.isChosen ? 'update' : take}
            options={[
              ...(update
                ? [{ value: 'update' as const, label: t('Update and keep my edits') }]
                : []),
              { value: 'add', label: t('Make a copy') },
              { value: 'replace', label: t('Replace the existing one') },
            ]}
            onChange={(next) => {
              update?.choose(next === 'update');
              if (next !== 'update') onTake(next);
            }}
          />
          {update?.isChosen && (
            <span className={styles.hint}>
              {t('You see what differs before anything changes.')}
            </span>
          )}
          {take === 'replace' && !update?.isChosen && (
            <span className={styles.hint}>{t('The existing one goes to the trash.')}</span>
          )}
        </div>
      )}
      {take !== 'skip' && !update?.isChosen && children}
    </section>
  );
}

function Names({ names }: { names: string[] }) {
  if (!names.length) return <p className={styles.hint}>{t('No variables yet')}</p>;
  const shown = names.slice(0, 60);
  return (
    <p className={styles.names}>
      {shown.map((name, index) => (
        <code key={index}>{name}</code>
      ))}
      {names.length > shown.length &&
        t('and {count} more {count:variable|variables}', { count: names.length - shown.length })}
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
        label={t('How to import globals')}
        value={value}
        options={[
          { value: 'missing', label: exists ? t('Add missing ones only') : t('Add') },
          ...(exists ? [{ value: 'overwrite' as const, label: t('Overwrite same names') }] : []),
          { value: 'skip', label: t("Don't import") },
        ]}
        onChange={onChange}
      />
      {exists > 0 && (
        <span className={styles.hint}>
          {t('{count} already {count:exists|exist}', { count: exists })}
        </span>
      )}
    </div>
  );
}
