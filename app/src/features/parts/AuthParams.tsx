import { ChevronRight, ShieldAlert } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealWithin } from '@/editor/place';
import { VariableField } from '@/editor/VariableField';
import type { AuthDoc, JsonValue, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import styles from './AuthParams.module.css';
import { type AuthParam, isAdvanced } from './authTypes';
import { ExtraParams } from './ExtraParams';
import { moveToSecret } from './secrets';

interface ParamsProps {
  params: AuthParam[];
  auth: AuthDoc;
  variables: VisibleVariable[];
  place: string | null;
  onChange: (key: string, value: JsonValue) => void;
  /** Đứng giữa các ô chính và phần mở rộng. */
  children?: ReactNode;
}

/** Các ô điền của một kiểu xác thực. Ô ít người cần nằm trong phần mở rộng. */
export function AuthParams({ params, auth, children, ...rest }: ParamsProps) {
  const shown = params.filter((param) => param.shown?.(auth) ?? true);
  const more = shown.filter((param) => isAdvanced(param, auth));
  const [open, setOpen] = useState(() => more.some((param) => isTouched(param, auth)));
  useRevealWithin(
    '/auth',
    (rest) => more.some(({ key }) => key === rest.split('/')[0]) && setOpen(true),
  );
  const list = (some: AuthParam[]) =>
    some.map((param) => <Param key={param.key} param={param} auth={auth} {...rest} />);
  return (
    <>
      {list(shown.filter((param) => !isAdvanced(param, auth)))}
      {children}
      {more.length > 0 && (
        <Button
          size="sm"
          variant="ghost"
          icon={ChevronRight}
          aria-expanded={open}
          className={styles.more}
          onClick={() => setOpen(!open)}
        >
          {t('Tham số khác')}
        </Button>
      )}
      {open && list(more)}
    </>
  );
}

/** File nhập từ nơi khác hay ghi cả những ô đang ở giá trị mặc định. */
function isTouched({ key, initial }: AuthParam, auth: AuthDoc): boolean {
  const value = auth[key];
  if (value === undefined || value === '' || value === (initial ?? '')) return false;
  return !(Array.isArray(value) && value.length === 0);
}

/** Một dòng của khung xác thực: tên ở trái, chỗ điền ở phải. */
export function AuthRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={styles.param}>
      <span className={styles.label}>{label}</span>
      <div className={styles.value}>{children}</div>
    </div>
  );
}

interface ParamProps extends Omit<ParamsProps, 'params' | 'children'> {
  param: AuthParam;
}

function Param({ param, auth, variables, place, onChange }: ParamProps) {
  const { key, kind = 'text', hint, placeholder, choices = [], initial } = param;
  const label = param.label();
  const value = auth[key] ?? initial ?? '';
  const text = typeof value === 'string' ? value : JSON.stringify(value);
  if (kind === 'flag') {
    return (
      <div className={styles.flag}>
        <Checkbox
          label={label}
          checked={value === true || value === 'true'}
          onChange={(next) => onChange(key, next)}
        />
      </div>
    );
  }
  if (kind === 'extras') {
    return (
      <ExtraParams
        label={label}
        hint={hint?.()}
        rows={value}
        places={param.places ?? []}
        place={`/auth/${key}`}
        variables={variables}
        onChange={(rows) => onChange(key, rows)}
      />
    );
  }
  const isCode = kind === 'code' || kind === 'secretCode';
  const isSecret = kind === 'secret' || kind === 'secretCode';
  return (
    <AuthRow label={label}>
      {kind === 'choice' && (
        <Select
          label={label}
          value={text}
          options={choices.map(({ value, label, about }) => ({
            value,
            label: label(),
            ...(about ? { description: about() } : {}),
          }))}
          onChange={(next) => onChange(key, next)}
        />
      )}
      {isCode && (
        <CodeEditor
          label={label}
          value={text}
          onChange={(next) => onChange(key, next)}
          language={kind === 'code' ? 'json' : 'text'}
          place={`/auth/${key}`}
          variables={variables}
          fit
          className={styles.code}
        />
      )}
      {(kind === 'text' || kind === 'secret') && (
        <VariableField
          label={label}
          value={text}
          onChange={(next) => onChange(key, next)}
          variables={variables}
          placeholder={placeholder}
          place={`/auth/${key}`}
        />
      )}
      {hint && <p className={styles.hint}>{hint()}</p>}
      {isSecret && isPlain(text) && (
        <Exposed
          onMove={async () => {
            const moved = await moveToSecret({ name: `${auth.type}-${key}`, value: text, place });
            if (moved) onChange(key, moved);
          }}
        />
      )}
    </AuthRow>
  );
}

/** Gõ thẳng giá trị thật thay vì dùng `{{biến}}`. */
const isPlain = (text: string) => text.trim() !== '' && !text.includes('{{');

function Exposed({ onMove }: { onMove: () => Promise<void> }) {
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" icon={ShieldAlert} onClick={() => void onMove()}>
          {t('Cất vào biến bí mật')}
        </Button>
      }
    >
      {t('Giá trị này sẽ nằm trong file của workspace, ai đọc được file là thấy.')}
    </Banner>
  );
}
