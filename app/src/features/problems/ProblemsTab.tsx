import { CircleCheck, FileCode, RefreshCw, TriangleAlert } from 'lucide-react';
import { useEffect } from 'react';
import type { Finding, FindingCode, Fix } from '@/engine/api';
import { openFile } from '@/features/parts/openFile';
import { ShowMore, useFirst } from '@/features/parts/ShowMore';
import { sentence, t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import styles from './problems.module.css';
import { applyFix, checkAll, useProblems } from './state';

const KINDS: Record<FindingCode, () => string> = {
  broken: () => t('Broken file'),
  conflictMarkers: () => t('Conflict markers left'),
  unknownKey: () => t('Unknown key'),
  duplicateId: () => t('Duplicate ID'),
  missingReference: () => t('Missing reference'),
  badFileName: () => t('File name'),
  duplicateVariable: () => t('Variable declared twice'),
  syncCopy: () => t('Copy made by syncing'),
  secretInFile: () => t('Secret in file'),
  leftoverFile: () => t('Leftover file'),
};

function fixLabel(fix: Fix): string {
  if (fix.type === 'newId') return t('Give a new ID');
  if (fix.type === 'rename') return t('Rename to {to}', { to: fix.to });
  return t('Remove key {key}', { key: fix.key });
}

function Row({ finding }: { finding: Finding }) {
  const { code, message, line, column, path, fix } = finding;
  const where = line
    ? column
      ? t('line {line}, column {column}', { line, column })
      : t('line {line}', { line })
    : '';
  // Folders can be renamed, but a folder is not edited like a file.
  const isFile = /\.[^/]+$/.test(path);
  return (
    <li className={styles.row}>
      <TriangleAlert size={14} aria-hidden className={styles.icon} />
      <div className={styles.words}>
        <p className={styles.message}>
          <span className={styles.kind}>{KINDS[code]()}</span>
          {sentence(message)}
        </p>
        {where && <p className={styles.where}>{where}</p>}
      </div>
      <div className={styles.actions}>
        {fix && (
          <Button size="sm" variant="primary" onClick={() => void applyFix(path, fix)}>
            {fixLabel(fix)}
          </Button>
        )}
        {code === 'conflictMarkers' && (
          <Button size="sm" onClick={() => runCommand('git.conflicts')}>
            {t('Resolve conflicts')}
          </Button>
        )}
        {isFile && (
          <Button size="sm" icon={FileCode} onClick={() => openFile(path, line)}>
            {t('Edit file')}
          </Button>
        )}
      </div>
    </li>
  );
}

/** Every broken or suspicious file of the workspace, grouped by file. */
export function ProblemsTab() {
  const { list, problem, checking } = useProblems();
  useEffect(() => void checkAll(), []);
  const files = new Map<string, Finding[]>();
  for (const finding of list ?? []) {
    files.set(finding.path, [...(files.get(finding.path) ?? []), finding]);
  }
  const { first, left, showMore } = useFirst([...files], 100);
  return (
    <div className={styles.page}>
      <header className={styles.head}>
        <h2 className={styles.title}>{t('Problems')}</h2>
        <span className={styles.where}>
          {list ? t('{count} {count:problem|problems}', { count: list.length }) : t('Checking…')}
        </span>
        <Button size="sm" icon={RefreshCw} busy={checking} onClick={() => void checkAll()}>
          {t('Check again')}
        </Button>
      </header>
      {problem && <Banner kind="error">{problem}</Banner>}
      {list && !list.length && (
        <EmptyState icon={CircleCheck} title={t('No problems found')}>
          {t(
            'Every file can be read, with no duplicate IDs or references to things that are gone.',
          )}
        </EmptyState>
      )}
      {first.map(([path, findings]) => (
        <section key={path} className={styles.file} aria-label={path}>
          <h3 className={styles.path}>{path}</h3>
          <ul className={styles.rows}>
            {findings.map((finding) => (
              <Row key={`${finding.code} ${finding.line} ${finding.message}`} finding={finding} />
            ))}
          </ul>
        </section>
      ))}
      <ShowMore left={left} onClick={showMore} />
    </div>
  );
}

export function ProblemsLabel() {
  return (
    <>
      <TriangleAlert size={14} aria-hidden />
      <span>{t('Problems')}</span>
    </>
  );
}
