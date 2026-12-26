import { ChevronRight, ShieldAlert, Vault } from 'lucide-react';
import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealWithin } from '@/editor/place';
import { VariableField } from '@/editor/VariableField';
import type { AuthDoc, JsonValue, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import type { Inherited } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { askForVaultItem, vaultPlace } from '@/state/vault';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import styles from './AuthEditor.module.css';
import { AUTH_KINDS, type AuthParam, authName, NO_AUTH } from './authKinds';
import { moveToSecret } from './secrets';
import { VaultPick, VaultValue } from './VaultPick';

interface Props {
  auth: AuthDoc | null;
  onChange: (auth: AuthDoc | null) => void;
  variables: VisibleVariable[];
  /** Nơi giữ biến bí mật tạo từ khung này. */
  place: string | null;
  /** Xác thực nhận từ cấp trên. Thiếu nghĩa là phần tử này không có cấp trên. */
  inherited?: Inherited<AuthDoc> | null | undefined;
}

const INHERIT = 'inherit';

/** Chọn kiểu xác thực và điền tham số. Dùng cho request, folder và collection. */
export function AuthEditor({ auth, onChange, variables, place, inherited }: Props) {
  const canInherit = inherited !== undefined;
  const type = auth?.type ?? (canInherit ? INHERIT : NO_AUTH);
  const kind = AUTH_KINDS.find((one) => one.type === type);
  const choose = (next: string) => {
    if (next === INHERIT) return onChange(null);
    if (next === NO_AUTH) return onChange(canInherit ? { type: NO_AUTH } : null);
    // Những tham số trùng tên, như username, đi theo sang kiểu mới.
    onChange({ ...(auth ?? {}), type: next });
  };
  const known = AUTH_KINDS.map((one) => ({ value: one.type, label: one.name() }));
  const options = [
    ...(canInherit ? [{ value: INHERIT, label: t('Theo cấp trên') }] : []),
    { value: NO_AUTH, label: t('Không xác thực') },
    ...known,
    ...(kind || type === INHERIT || type === NO_AUTH ? [] : [{ value: type, label: type }]),
  ];
  return (
    <div className={styles.editor}>
      <div className={styles.kind}>
        <Select label={t('Kiểu xác thực')} value={type} options={options} onChange={choose} />
        {kind && <p className={styles.about}>{kind.about()}</p>}
      </div>
      <div className={styles.params}>
        {type === INHERIT && <FromAbove inherited={inherited ?? null} />}
        {type === NO_AUTH && (
          <p className={styles.about}>
            {t('Request được gửi đi mà không kèm thông tin đăng nhập nào.')}
          </p>
        )}
        {kind && auth && (
          <Params
            key={type}
            params={kind.params}
            auth={auth}
            variables={variables}
            place={place}
            onChange={(key, value) => onChange({ ...auth, [key]: value })}
          />
        )}
      </div>
    </div>
  );
}

function FromAbove({ inherited }: { inherited: Inherited<AuthDoc> | null }) {
  if (!inherited) {
    return (
      <p className={styles.about}>
        {t(
          'Chưa folder hay collection nào phía trên đặt xác thực, nên request được gửi đi không kèm thông tin đăng nhập.',
        )}
      </p>
    );
  }
  const { value, from } = inherited;
  return (
    <p className={styles.about}>
      {t('Đang dùng {kind} đặt ở', { kind: authName(value) })}{' '}
      <button type="button" className={styles.link} onClick={() => openItem(from.id)}>
        {from.name}
      </button>
    </p>
  );
}

interface ParamsProps {
  params: AuthParam[];
  auth: AuthDoc;
  variables: VisibleVariable[];
  place: string | null;
  onChange: (key: string, value: JsonValue) => void;
}

function Params({ params, auth, ...rest }: ParamsProps) {
  const shown = params.filter((param) => param.shown?.(auth) ?? true);
  const more = shown.filter(({ advanced }) => advanced);
  const touched = more.some(({ key }) => auth[key] !== undefined && auth[key] !== '');
  const [open, setOpen] = useState(touched);
  useRevealWithin('/auth', (key) => more.some((param) => param.key === key) && setOpen(true));
  const list = (some: AuthParam[]) =>
    some.map((param) => <Param key={param.key} param={param} auth={auth} {...rest} />);
  return (
    <>
      {list(shown.filter(({ advanced }) => !advanced))}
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

interface ParamProps extends Omit<ParamsProps, 'params'> {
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
  const isCode = kind === 'code' || kind === 'secretCode';
  const isSecret = kind === 'secret' || kind === 'secretCode';
  const pick = isSecret && (
    <VaultPick
      value={text}
      onPick={(place) => onChange(key, place)}
      suggestedName={nameFor(auth.type, label)}
    />
  );
  return (
    <div className={styles.param}>
      <span className={styles.label}>{label}</span>
      <div className={styles.value}>
        {kind === 'choice' && (
          <Select
            label={label}
            value={text}
            options={choices.map((choice) => ({ value: choice.value, label: choice.label() }))}
            onChange={(next) => onChange(key, next)}
          />
        )}
        {isCode && (
          <div className={styles.withPick}>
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
            {pick}
          </div>
        )}
        {(kind === 'text' || kind === 'secret') && (
          <div className={styles.withPick}>
            <VariableField
              label={label}
              value={text}
              onChange={(next) => onChange(key, next)}
              variables={variables}
              placeholder={placeholder}
              place={`/auth/${key}`}
            />
            {pick}
          </div>
        )}
        {isSecret && <VaultValue value={text} />}
        {hint && <p className={styles.hint}>{hint()}</p>}
        {isSecret && isPlain(text) && (
          <Exposed
            onVault={async () => {
              const name = await askForVaultItem({ name: nameFor(auth.type, label), value: text });
              if (name) onChange(key, vaultPlace(name));
            }}
            onMove={async () => {
              const moved = await moveToSecret({ name: `${auth.type}-${key}`, value: text, place });
              if (moved) onChange(key, moved);
            }}
          />
        )}
      </div>
    </div>
  );
}

/** Gõ thẳng giá trị thật thay vì dùng `{{biến}}`. */
const isPlain = (text: string) => text.trim() !== '' && !text.includes('{{');

const nameFor = (type: string, label: string) => `${authName({ type })} ${label}`;

interface ExposedProps {
  onVault: () => Promise<void>;
  onMove: () => Promise<void>;
}

function Exposed({ onVault, onMove }: ExposedProps) {
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" icon={Vault} onClick={() => void onVault()}>
            {t('Cất vào két')}
          </Button>
          <Button size="sm" icon={ShieldAlert} onClick={() => void onMove()}>
            {t('Cất vào biến bí mật')}
          </Button>
        </>
      }
    >
      {t('Giá trị này sẽ nằm trong file của workspace, ai đọc được file là thấy.')}
    </Banner>
  );
}
