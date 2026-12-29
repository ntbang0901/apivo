import { ChevronRight, Eye, EyeOff, ShieldAlert, Vault } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { maskText } from '@/editor/maskText';
import { useRevealWithin } from '@/editor/place';
import { VariableField } from '@/editor/VariableField';
import type { AuthDoc, JsonValue, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { askForVaultItem, vaultPlace } from '@/state/vault';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import styles from './AuthParams.module.css';
import { authName } from './authKinds';
import { type AuthParam, isAdvanced } from './authTypes';
import { ExtraParams } from './ExtraParams';
import { moveToSecret } from './secrets';
import { VaultPick, VaultValue } from './VaultPick';

interface ParamsProps {
  params: AuthParam[];
  auth: AuthDoc;
  variables: VisibleVariable[];
  place: string | null;
  onChange: (key: string, value: JsonValue) => void;
  /** Sits between the main fields and the advanced part. */
  children?: ReactNode;
}

/** The fields of one authorization type. Rarely needed ones are in the advanced part. */
export function AuthParams({ params, auth, children, ...rest }: ParamsProps) {
  const shown = params.filter((param) => param.shown?.(auth) ?? true);
  const more = shown.filter((param) => isAdvanced(param, auth));
  const [open, setOpen] = useHeld(
    `auth ${auth.type} ${params[0]?.key}`,
    more.some((param) => isTouched(param, auth)),
  );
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
          {t('Other parameters')}
        </Button>
      )}
      {open && list(more)}
    </>
  );
}

/** Files imported from elsewhere often record fields still at their default. */
function isTouched({ key, initial }: AuthParam, auth: AuthDoc): boolean {
  const value = auth[key];
  if (value === undefined || value === '' || value === (initial ?? '')) return false;
  return !(Array.isArray(value) && value.length === 0);
}

/** One row of the authorization pane: name on the left, input on the right. */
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
  const [seen, setSeen] = useState(false);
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
  const suggestedName = `${authName(auth)} ${label}`;
  const controls = isSecret && (
    <>
      <IconButton
        label={seen ? t('Hide value') : t('Show value')}
        icon={seen ? EyeOff : Eye}
        onClick={() => setSeen(!seen)}
      />
      <VaultPick
        value={text}
        onPick={(place) => onChange(key, place)}
        suggestedName={suggestedName}
      />
    </>
  );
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
        <div className={styles.withPick}>
          <CodeEditor
            label={label}
            value={text}
            onChange={(next) => onChange(key, next)}
            language={kind === 'code' ? 'json' : 'text'}
            place={`/auth/${key}`}
            variables={variables}
            extensions={isSecret && !seen ? maskText : undefined}
            fit
            className={styles.code}
          />
          {controls}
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
            masked={isSecret && !seen}
          />
          {controls}
        </div>
      )}
      {isSecret && <VaultValue value={text} />}
      {hint && <p className={styles.hint}>{hint()}</p>}
      {isSecret && isPlain(text) && (
        <Exposed
          onVault={async () => {
            const name = await askForVaultItem({ name: suggestedName, value: text });
            if (name) onChange(key, vaultPlace(name));
          }}
          onMove={async () => {
            const moved = await moveToSecret({ name: `${auth.type}-${key}`, value: text, place });
            if (moved) onChange(key, moved);
          }}
        />
      )}
    </AuthRow>
  );
}

/** Typing the real value instead of using `{{variables}}`. */
const isPlain = (text: string) => text.trim() !== '' && !text.includes('{{');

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
            {t('Move to the vault')}
          </Button>
          <Button size="sm" icon={ShieldAlert} onClick={() => void onMove()}>
            {t('Move to a secret variable')}
          </Button>
        </>
      }
    >
      {t(
        'This value will be written to a workspace file, where anyone who can read the file sees it.',
      )}
    </Banner>
  );
}
