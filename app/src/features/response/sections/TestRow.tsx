import clsx from 'clsx';
import { Check, CircleSlash, X } from 'lucide-react';
import type { Ref } from 'react';
import type { ScriptPhase, ScriptProblem, TestView } from '@/engine/api';
import { showChecks } from '@/features/parts/checks';
import { showScript } from '@/features/parts/scriptPlace';
import { t } from '@/i18n';
import { requestOf } from '@/state/send';
import { nodeOf } from '@/state/tree';
import { Banner } from '@/ui/Notice';
import { readAssertion } from './assertion';
import styles from './TestsSection.module.css';

const ICONS = { passed: Check, failed: X, skipped: CircleSlash };

interface RowProps {
  id: string;
  test: TestView;
  /** Tên của trạng thái, cho trình đọc màn hình. */
  label: string;
  /** Chỗ của dòng trong cả danh sách, vì các dòng ở xa không được vẽ. */
  index: number;
  count: number;
  ref: Ref<HTMLLIElement>;
}

export function TestRow({ id, test, label, index, count, ref }: RowProps) {
  const { state, name, message, owner, ownerId, phase, line, check } = test;
  const Icon = ICONS[state];
  const compared = message ? readAssertion(message) : null;
  return (
    <li
      ref={ref}
      data-index={index}
      aria-posinset={index + 1}
      aria-setsize={count}
      className={styles.row}
    >
      <Icon size={14} aria-label={label} className={clsx(styles.icon, styles[state])} />
      <div className={clsx(styles.body, 'selectable')}>
        <div>{name}</div>
        {compared ? (
          <>
            {compared.lead && <div className={styles.lead}>{compared.lead}</div>}
            <dl className={styles.compared}>
              <div>
                <dt>{t('Mong đợi')}</dt>
                <dd>{compared.expected}</dd>
              </div>
              <div>
                <dt>{t('Thực tế')}</dt>
                <dd>{compared.actual}</dd>
              </div>
            </dl>
          </>
        ) : (
          message && <div className={styles.message}>{message}</div>
        )}
      </div>
      <Where id={id} owner={owner} ownerId={ownerId} phase={phase} line={line} isCheck={check} />
    </li>
  );
}

export function ScriptError({ id, problem }: { id: string; problem: ScriptProblem }) {
  const { phase, owner, ownerId, name, message, stack, line } = problem;
  return (
    <Banner
      kind="error"
      actions={<Where id={id} owner={owner} ownerId={ownerId} phase={phase} line={line} />}
    >
      <div>
        {phase === 'beforeRequest'
          ? t('Script trước khi gửi của {owner} bị lỗi', { owner })
          : t('Script sau khi nhận của {owner} bị lỗi', { owner })}
      </div>
      <div className={clsx(styles.message, 'selectable')}>
        {name}: {message}
      </div>
      {stack && (
        <details className={styles.stack}>
          <summary>{t('Chi tiết')}</summary>
          <pre className="selectable">{stack}</pre>
        </details>
      )}
    </Banner>
  );
}

interface WhereProps {
  id: string;
  owner: string;
  ownerId: string | null;
  phase: ScriptPhase;
  line: number | null;
  /** Test do bảng Kiểm tra sinh ra. */
  isCheck?: boolean;
}

/** Test hay lỗi đến từ đâu. Bấm vào là tới đúng dòng của script, hoặc tới bảng Kiểm tra. */
function Where({ id, owner, ownerId, phase, line, isCheck = false }: WhereProps) {
  const request = requestOf(id);
  // Script nằm ở request đã bị xóa thì không còn chỗ nào để tới.
  const isGone = request !== id && !nodeOf(ownerId) && !nodeOf(request);
  if (ownerId === null || isGone) return <span className={styles.owner}>{owner}</span>;
  if (isCheck) {
    return (
      <button
        type="button"
        className={styles.link}
        onClick={() => showChecks(nodeOf(ownerId)?.id ?? request)}
      >
        {t('{owner}, bảng Kiểm tra', { owner })}
      </button>
    );
  }
  return (
    <button
      type="button"
      className={styles.link}
      onClick={() => showScript(request, { owner: ownerId, phase, line })}
    >
      {line ? t('{owner}, dòng {line}', { owner, line }) : owner}
    </button>
  );
}
