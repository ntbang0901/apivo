import type { EditorView } from '@codemirror/view';
import { type ReactNode, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { PayloadKind, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { useFormatting } from '../formatting';
import { FormatButton } from '../formatting/FormatButton';
import { useLoaded } from '../useLoaded';
import { languageOfPayload, payloadOptions } from './kinds';
import styles from './Payload.module.css';
import { isBinary } from './payload';

export interface PayloadValue {
  type: PayloadKind;
  text: string;
}

interface Props {
  /** ID của mục đang soạn, cho phím làm đẹp. */
  id: string;
  label: string;
  kinds: readonly PayloadKind[];
  value: PayloadValue;
  onChange: (value: PayloadValue) => void;
  variables?: VisibleVariable[];
  /** Địa chỉ của chữ này trong tài liệu, để kết quả tìm mở tới đúng dòng. */
  place?: string;
  /** Nút đứng cuối thanh, ví dụ nút gửi tin. */
  actions?: ReactNode;
}

/** Đợi người dùng ngừng gõ rồi mới kiểm. */
const PAUSE = 400;

/** Chỗ sai trong tin đang soạn, `null` khi không thấy gì. */
function useProblem(type: PayloadKind, text: string): string | null {
  // Byte chỉ biết được sau khi thay biến.
  const isChecked =
    Boolean(text.trim()) &&
    (type === 'json' || type === 'xml' || (isBinary(type) && !text.includes('{{')));
  const { value, problem } = useLoaded(
    isChecked ? `${type}\n${text}` : null,
    async () => {
      if (type === 'json' || type === 'xml') {
        await call('text.format', { text, kind: type, indent: '  ' });
      } else await call('text.encode', { kind: type, text });
      return true;
    },
    PAUSE,
  );
  // Giữ câu cũ trong lúc kiểm lần mới, để dải báo không chớp theo từng phím.
  const last = useRef<{ type: PayloadKind; problem: string | null } | null>(null);
  if (value !== null || problem !== null) last.current = { type, problem };
  return isChecked && last.current?.type === type ? last.current.problem : null;
}

/** Ô soạn một tin nhắn: chọn kiểu, gõ nội dung, biết ngay chỗ sai. */
export function PayloadEditor(props: Props) {
  const { id, label, kinds, value, onChange, variables, place, actions } = props;
  const { type, text } = value;
  const view = useRef<EditorView | null>(null);
  const format = type === 'json' || type === 'xml' || type === 'html' ? type : null;
  useFormatting(id, view, format);
  const problem = useProblem(type, text);
  return (
    <div className={styles.payload}>
      <div className={styles.bar}>
        <Select
          size="sm"
          plain
          label={t('Content type')}
          value={type}
          options={payloadOptions(kinds)}
          onChange={(type) => onChange({ type, text })}
        />
        {format && <FormatButton id={id} />}
        <div className={styles.end}>{actions}</div>
      </div>
      <CodeEditor
        ref={view}
        label={label}
        value={text}
        language={languageOfPayload(type)}
        stateKey={`payload ${id}`}
        place={place}
        {...(variables ? { variables } : {})}
        onChange={(text) => onChange({ type, text })}
        className={styles.text}
      />
      {problem && (
        <Banner kind="warn">
          {isBinary(type)
            ? t("Can't send yet. {problem}", { problem })
            : t("{kind} isn't valid. {problem}. It is still sent exactly as typed.", {
                kind: type.toUpperCase(),
                problem,
              })}
        </Banner>
      )}
    </div>
  );
}
