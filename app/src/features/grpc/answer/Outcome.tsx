import type { GrpcDetail, GrpcResult } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { useSends } from '@/state/send';
import { Banner } from '@/ui/Notice';
import styles from './Answer.module.css';

/** Mã khác 0: câu của server và các chi tiết đi kèm, đọc được ngay không phải giải mã. */
export function Outcome({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const result = report?.response ? report.grpc : null;
  if (!report || !result) return null;
  const notes = report.warnings;
  if (result.code === 0 && !notes.length && !result.dropped) return null;
  return (
    <div className={styles.outcome}>
      {notes.map((note) => (
        <Banner key={note} kind="warn">
          {sentence(note)}
        </Banner>
      ))}
      {result.dropped > 0 && (
        <Banner kind="warn">
          {t('Phản hồi chỉ giữ các tin cuối, đã bỏ {count} tin đầu.', { count: result.dropped })}
        </Banner>
      )}
      {result.code !== 0 && <Refusal result={result} />}
    </div>
  );
}

function Refusal({ result }: { result: GrpcResult }) {
  return (
    <Banner kind="error">
      <div className={styles.refusal}>
        <strong>
          {result.code} {result.name}
        </strong>
        <span className="selectable">{sentence(result.message || result.explain)}</span>
        {result.details.map((detail, index) => (
          // Chi tiết không có gì riêng để làm khóa.
          <Detail key={index} detail={detail} />
        ))}
      </div>
    </Banner>
  );
}

interface Violation {
  field?: string;
  description?: string;
}

/** `BadRequest` thì hiện từng trường sai, loại khác hiện JSON. */
function Detail({ detail }: { detail: GrpcDetail }) {
  const fields = violations(detail);
  if (fields.length) {
    return (
      <ul className={styles.violations}>
        {fields.map(({ field, description }, index) => (
          <li key={index} className="selectable">
            <code>{field}</code> {description}
          </li>
        ))}
      </ul>
    );
  }
  return (
    <details>
      <summary>{detail.kind}</summary>
      <pre className="selectable">{detail.json}</pre>
    </details>
  );
}

function violations({ kind, json }: GrpcDetail): Violation[] {
  if (!kind.endsWith('BadRequest')) return [];
  try {
    const found = JSON.parse(json) as { field_violations?: Violation[] };
    return found.field_violations ?? [];
  } catch {
    return [];
  }
}
