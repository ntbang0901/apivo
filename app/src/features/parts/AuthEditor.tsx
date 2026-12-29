import type { AuthDoc, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import type { Inherited } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { ItemName } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import styles from './AuthEditor.module.css';
import { AuthParams } from './AuthParams';
import { AUTH_KINDS, authName, NO_AUTH } from './authKinds';

interface Props {
  auth: AuthDoc | null;
  onChange: (auth: AuthDoc | null) => void;
  variables: VisibleVariable[];
  /** Where secret variables created from this pane are kept. */
  place: string | null;
  /** Authorization inherited from a parent. Missing means this item has no parent. */
  inherited?: Inherited<AuthDoc> | null | undefined;
}

const INHERIT = 'inherit';

/** Chooses the authorization type and fills its parameters. For requests, folders and collections. */
export function AuthEditor({ auth, onChange, variables, place, inherited }: Props) {
  const canInherit = inherited !== undefined;
  const type = auth?.type ?? (canInherit ? INHERIT : NO_AUTH);
  const kind = AUTH_KINDS.find((one) => one.type === type);
  const Panel = panelFor(type)?.component;
  const choose = (next: string) => {
    if (next === INHERIT) return onChange(null);
    if (next === NO_AUTH) return onChange(canInherit ? { type: NO_AUTH } : null);
    // Parameters of the same name, like username, carry over to the new type.
    const start = AUTH_KINDS.find((one) => one.type === next)?.start?.(auth ?? {});
    onChange({ ...start, ...(auth ?? {}), type: next });
  };
  const known = AUTH_KINDS.map((one) => ({ value: one.type, label: one.name() }));
  const options = [
    ...(canInherit ? [{ value: INHERIT, label: t('Inherit') }] : []),
    { value: NO_AUTH, label: t('No auth') },
    ...known,
    ...(kind || type === INHERIT || type === NO_AUTH ? [] : [{ value: type, label: type }]),
  ];
  return (
    <div className={styles.editor}>
      <div className={styles.kind}>
        <Select label={t('Auth type')} value={type} options={options} onChange={choose} />
        {kind && <p className={styles.about}>{kind.about()}</p>}
      </div>
      <div className={styles.params}>
        {type === INHERIT && <FromAbove inherited={inherited ?? null} place={place} />}
        {type === NO_AUTH && (
          <p className={styles.about}>{t('The request is sent without any credentials.')}</p>
        )}
        {Panel && auth && (
          <Safe place={`auth:${type}`}>
            <Panel key={type} auth={auth} onChange={onChange} variables={variables} place={place} />
          </Safe>
        )}
        {kind && !Panel && auth && (
          <AuthParams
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

const panelFor = (type: string) => contributions('authPanels').find(({ id }) => id === type);

interface FromAboveProps {
  inherited: Inherited<AuthDoc> | null;
  place: string | null;
}

function FromAbove({ inherited, place }: FromAboveProps) {
  if (!inherited) {
    return (
      <p className={styles.about}>
        {t('No folder or collection above sets auth, so the request is sent without credentials.')}
      </p>
    );
  }
  const { value, from } = inherited;
  const More = panelFor(value.type)?.inherited;
  return (
    <>
      <p className={styles.about}>
        {t('Using {kind} set in', { kind: authName(value) })}{' '}
        <button type="button" className={styles.link} onClick={() => openItem(from.id)}>
          <ItemName name={from.name} />
        </button>
      </p>
      {More && (
        <Safe place={`authInherited:${value.type}`} small>
          <More auth={value} place={place} />
        </Safe>
      )}
    </>
  );
}
