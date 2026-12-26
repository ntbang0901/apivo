import clsx from 'clsx';
import { Eye } from 'lucide-react';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import type { JsonValue, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { GLOBALS, nameOf, nodeOf } from '@/state/tree';
import { activeEnvironment, findVariable, originOf } from '@/state/variables';
import { useVaultItems, vaultItemOf, vaultTrouble } from '@/state/vault';
import { Button, IconButton } from '@/ui/Button';
import { Floating } from '@/ui/Floating';
import { toastError } from '@/ui/toast';
import { useDynamicVariables } from './dynamic';
import { shownValue } from './template';
import styles from './VariableCard.module.css';
import { VaultForm } from './VaultForm';

interface Props {
  name: string;
  /** Chữ `{{tên}}` mà thẻ này nói về. */
  place: HTMLElement;
  variables: VisibleVariable[];
  /** Mở bằng một cú bấm chứ không phải rê chuột, nên cho gõ ngay. */
  editNow?: boolean;
  onClose: () => void;
}

const LEAVE_DELAY = 220;

/** Thẻ hiện khi rê chuột lên một biến: giá trị đang dùng, đến từ đâu, và sửa ngay tại chỗ. */
export function VariableCard({ name, place, variables, editNow = false, onClose }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const dynamic = useDynamicVariables().find((one) => one.name === name);
  const variable = findVariable(variables, name);
  const items = useVaultItems();
  /** Biến của môi trường cũng có thể lấy giá trị từ két. */
  const inVault = vaultItemOf(name) ?? variable?.fromVault ?? null;
  const item = items.find((one) => one.name === inVault);
  const trouble = inVault === null ? null : vaultTrouble(inVault, items);
  useLeave([place, box], onClose);
  return (
    <Floating
      role="dialog"
      aria-label={t('Biến {name}', { name })}
      anchor={() => place.getBoundingClientRect()}
      className={styles.card}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Escape') onClose();
      }}
    >
      <div ref={box} className={styles.content}>
        <div className={styles.head}>
          <strong className="mono selectable">{name}</strong>
          <span className={clsx(styles.origin, trouble && styles.trouble)}>
            {trouble ??
              (variable ? originOf(variable) : dynamic ? t('Biến có sẵn') : t('Chưa có biến này'))}
          </span>
        </div>
        {variable?.fromVault && (
          <p className={styles.about}>
            {t('Lấy từ mục “{name}” trong két', { name: variable.fromVault })}
          </p>
        )}
        {inVault !== null ? (
          <VaultForm
            key={`${inVault} ${item?.id}`}
            name={inVault}
            item={item}
            editNow={editNow}
            onDone={onClose}
          />
        ) : dynamic ? (
          <p className={styles.about}>{dynamic.about}</p>
        ) : (
          <ValueForm
            key={name}
            name={name}
            variable={variable}
            editNow={editNow}
            onDone={onClose}
          />
        )}
      </div>
    </Floating>
  );
}

interface FormProps {
  name: string;
  variable: VisibleVariable | undefined;
  editNow: boolean;
  onDone: () => void;
}

function ValueForm({ name, variable, editNow, onDone }: FormProps) {
  const initial = variable && !variable.secret ? shownValue(variable) : '';
  const [text, setText] = useState(initial);
  const [seen, setSeen] = useState(!variable?.secret);
  const scope = variable?.scope ?? activeEnvironment() ?? GLOBALS;
  const place = nodeOf(scope);
  const reveal = async () => {
    const value = await call('variables.reveal', { scope, name });
    setText(value ?? '');
    setSeen(true);
  };
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    event.stopPropagation();
    const value = likeBefore(text, variable?.value ?? null);
    try {
      await call('variables.set', { scope, name, value, secret: variable?.secret ?? false });
      onDone();
    } catch (error) {
      toastError(t('Chưa đặt được giá trị'), error);
    }
  };
  return (
    <form className={styles.form} onSubmit={(event) => void submit(event)}>
      <input
        // biome-ignore lint/a11y/noAutofocus: chỉ khi người dùng vừa bấm để sửa giá trị
        autoFocus={editNow}
        aria-label={t('Giá trị trên máy này')}
        className={styles.value}
        type={seen ? 'text' : 'password'}
        value={text}
        placeholder={variable?.secret && !seen ? '••••••' : t('Giá trị')}
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => setText(event.target.value)}
      />
      {!seen && <IconButton label={t('Hiện giá trị')} icon={Eye} onClick={() => void reveal()} />}
      <Button type="submit" size="sm" disabled={text === initial && Boolean(variable)}>
        {variable
          ? t('Đặt')
          : t('Thêm vào {scope}', { scope: place ? nameOf(place) : t('Biến toàn cục') })}
      </Button>
    </form>
  );
}

/** Giữ kiểu cũ của giá trị: số vẫn là số, nếu chữ mới còn đọc được thành số. */
export function likeBefore(text: string, old: JsonValue): JsonValue {
  if (typeof old === 'string' || old === null) return text;
  try {
    const parsed = JSON.parse(text) as JsonValue;
    return typeof parsed === typeof old ? parsed : text;
  } catch {
    return text;
  }
}

/** Đóng khi chuột rời cả biến lẫn thẻ, trừ lúc người dùng đang gõ trong thẻ. */
function useLeave(places: (HTMLElement | { current: HTMLElement | null })[], onLeave: () => void) {
  const latest = useRef({ places, onLeave });
  latest.current = { places, onLeave };
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const elements = () =>
      latest.current.places.map((place) => ('current' in place ? place.current : place));
    const follow = ({ clientX, clientY }: PointerEvent) => {
      const near = elements().some((element) => {
        const box = element?.closest('[popover]') ?? element;
        const { left, right, top, bottom } = box?.getBoundingClientRect() ?? new DOMRect();
        return (
          clientX >= left - 4 && clientX <= right + 4 && clientY >= top - 6 && clientY <= bottom + 6
        );
      });
      const typing = elements().some((element) => element?.contains(document.activeElement));
      if (near || typing) {
        clearTimeout(timer);
        timer = undefined;
      } else {
        timer ??= setTimeout(() => latest.current.onLeave(), LEAVE_DELAY);
      }
    };
    const press = ({ target }: PointerEvent) => {
      const inside = elements().some((element) =>
        (element?.closest('[popover]') ?? element)?.contains(target as Node),
      );
      if (!inside) latest.current.onLeave();
    };
    document.addEventListener('pointermove', follow);
    document.addEventListener('pointerdown', press, true);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('pointermove', follow);
      document.removeEventListener('pointerdown', press, true);
    };
  }, []);
}
