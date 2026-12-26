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
  broken: () => t('File hỏng'),
  conflictMarkers: () => t('Còn dấu xung đột'),
  unknownKey: () => t('Khóa lạ'),
  duplicateId: () => t('ID trùng'),
  missingReference: () => t('Tham chiếu mất'),
  badFileName: () => t('Tên file'),
  duplicateVariable: () => t('Biến khai báo trùng'),
  syncCopy: () => t('Bản chép do đồng bộ'),
  secretInFile: () => t('Bí mật trong file'),
};

function fixLabel(fix: Fix): string {
  if (fix.type === 'newId') return t('Cấp ID mới');
  if (fix.type === 'rename') return t('Đổi tên thành {to}', { to: fix.to });
  return t('Bỏ khóa {key}', { key: fix.key });
}

function Row({ finding }: { finding: Finding }) {
  const { code, message, line, column, path, fix } = finding;
  const where = line
    ? column
      ? t('dòng {line}, cột {column}', { line, column })
      : t('dòng {line}', { line })
    : '';
  // Đổi tên được cả thư mục, mà thư mục thì không sửa như file.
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
            {t('Giải quyết xung đột')}
          </Button>
        )}
        {isFile && (
          <Button size="sm" icon={FileCode} onClick={() => openFile(path, line)}>
            {t('Sửa file')}
          </Button>
        )}
      </div>
    </li>
  );
}

/** Mọi file hỏng hay đáng ngờ của workspace, gom theo file. */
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
        <h2 className={styles.title}>{t('Vấn đề')}</h2>
        <span className={styles.where}>
          {list ? t('{count} vấn đề', { count: list.length }) : t('Đang soát…')}
        </span>
        <Button size="sm" icon={RefreshCw} busy={checking} onClick={() => void checkAll()}>
          {t('Soát lại')}
        </Button>
      </header>
      {problem && <Banner kind="error">{problem}</Banner>}
      {list && !list.length && (
        <EmptyState icon={CircleCheck} title={t('Không thấy vấn đề nào')}>
          {t('Mọi file đọc được, không có ID trùng hay tham chiếu tới thứ đã mất.')}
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
      <span>{t('Vấn đề')}</span>
    </>
  );
}
