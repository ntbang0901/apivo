import { useRef } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { TRIAL } from '@/state/trials';
import { findVariable, originOf, whereOf } from '@/state/variables';
import { Floating } from '@/ui/Floating';
import { useDynamicVariables, useVariableFunctions } from './dynamic';
import { type Expression, plainName, readExpression } from './expression';
import { useLeave } from './leave';
import { MissingForm } from './MissingForm';
import { nameToEdit, shownValue } from './template';
import { variableTools } from './tools';
import { ValueForm } from './ValueForm';
import styles from './VariableCard.module.css';

/** Cất chữ đang gõ dở trong thẻ. `null` khi chưa gõ gì mới. */
export type Keep = (() => void) | null;

interface Props {
  /** Phần nằm giữa hai cặp ngoặc nhọn. */
  name: string;
  /** Chữ `{{tên}}` mà thẻ này nói về. */
  place: HTMLElement;
  variables: VisibleVariable[];
  /** Mở bằng một cú bấm hay phím chứ không phải rê chuột, nên cho gõ ngay. */
  editNow?: boolean;
  onClose: () => void;
}

/** Thẻ của một biến: giá trị đang dùng, đến từ đâu, đang che gì, và sửa ngay tại chỗ. */
export function VariableCard({ name, place, variables, editNow = false, onClose }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const known = useVariableFunctions();
  const dynamic = useDynamicVariables().find((one) => one.name === name);
  const expression = findVariable(variables, name) ? null : readExpression(name, known);
  const own = nameToEdit(name, variables);
  const variable = own === null ? undefined : findVariable(variables, own);
  const hidden = variables.filter((one) => one.name === own && one.shadowed);
  const typed = useRef<Keep>(null);
  const isClosed = useRef(false);
  // Đóng thẻ thì con trỏ về chỗ cũ, và việc đó không được tính là người dùng vừa rời thẻ.
  const close = () => {
    if (isClosed.current) return;
    isClosed.current = true;
    onClose();
  };
  const keepAndClose = () => {
    if (!isClosed.current) typed.current?.();
    close();
  };
  useLeave([place, box], close, keepAndClose);
  const anchor = useAnchor(place);
  return (
    <Floating
      role="dialog"
      aria-label={t('Biến {name}', { name })}
      anchor={anchor}
      className={styles.card}
      data-own-keys="Mod+Enter"
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.nativeEvent.isComposing) return;
        if (event.key === 'Escape') close();
        else if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) keepAndClose();
        else if (event.key === 'F2' && variable && variable.scope !== TRIAL) {
          event.preventDefault();
          keepAndClose();
          void variableTools().rename?.(variable.scope, variable.name);
        }
      }}
    >
      <div ref={box} className={styles.content}>
        <div className={styles.head}>
          <strong className="mono selectable">{own ?? name}</strong>
          <span className={styles.origin}>
            {variable
              ? originOf(variable)
              : dynamic
                ? t('Biến có sẵn')
                : own !== null && t('Chưa có biến này')}
          </span>
        </div>
        {dynamic && <p className={styles.about}>{dynamic.about}</p>}
        {expression && <About expression={expression} />}
        {own !== null &&
          (variable && variable.scope !== TRIAL ? (
            <ValueForm
              key={own}
              variable={variable}
              editNow={editNow}
              typed={typed}
              onDone={close}
            />
          ) : (
            <MissingForm
              key={own}
              name={own}
              trial={variable ? shownValue(variable) : null}
              where={whereOf(variables)}
              editNow={editNow}
              typed={typed}
              onDone={close}
            />
          ))}
        {variable && variable.scope !== TRIAL && (
          <p className={styles.about}>{t('Chỉ đổi trên máy này, file chung giữ nguyên.')}</p>
        )}
        {hidden.map((one) => (
          <p key={one.scope} className={styles.about}>
            {t('Che giá trị ở {scope}: {value}', {
              scope: originOf(one),
              value: shownValue(one) || t('trống'),
            })}
          </p>
        ))}
        {variable && variable.scope !== TRIAL && (
          <Links variable={variable} onDone={keepAndClose} />
        )}
      </div>
    </Floating>
  );
}

/** Chữ được tô màu lại thì phần tử cũ biến mất, thẻ vẫn phải đứng yên ở chỗ của nó. */
function useAnchor(place: HTMLElement): () => DOMRect {
  const last = useRef(new DOMRect());
  return () => {
    if (place.isConnected) last.current = place.getBoundingClientRect();
    return last.current;
  };
}

function About({ expression: { source, calls, strange } }: { expression: Expression }) {
  return (
    <>
      {source.kind === 'question' && (
        <p className={styles.about}>
          {source.masked
            ? t('App hỏi giá trị mỗi lần gửi, che đi và không nhớ lại.')
            : t('App hỏi giá trị lúc gửi, không ghi vào file nào.')}
        </p>
      )}
      {source.kind === 'file' && (
        <p className={styles.about}>
          {t('Đọc file {path} lúc gửi.', { path: source.path || '?' })}
        </p>
      )}
      {source.kind === 'response' && (
        <p className={styles.about}>
          {source.path
            ? t('Lấy {path} trong response mới nhất của “{request}”.', {
                path: source.path,
                request: plainName(source.request),
              })
            : t('Lấy cả response mới nhất của “{request}”.', {
                request: plainName(source.request),
              })}
        </p>
      )}
      {strange ? (
        <p className={styles.problem}>{t('Không có hàm tên {name}', { name: strange })}</p>
      ) : (
        calls.length > 0 && (
          <p className={styles.about}>{t('Rồi đưa qua: {calls}', { calls: calls.join(' → ') })}</p>
        )
      )}
    </>
  );
}

function Links({ variable, onDone }: { variable: VisibleVariable; onDone: () => void }) {
  const { open, rename, findUses } = variableTools();
  const { scope, name } = variable;
  const link = (label: string, run: typeof open) =>
    run && (
      <button
        type="button"
        onClick={() => {
          onDone();
          void run(scope, name);
        }}
      >
        {label}
      </button>
    );
  return (
    <div className={styles.links}>
      {link(t('Mở nơi khai báo'), open)}
      {link(t('Đổi tên…'), rename)}
      {link(t('Tìm nơi dùng'), findUses)}
    </div>
  );
}
