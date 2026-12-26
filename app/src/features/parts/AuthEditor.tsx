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
  const Panel = panelFor(type)?.component;
  const choose = (next: string) => {
    if (next === INHERIT) return onChange(null);
    if (next === NO_AUTH) return onChange(canInherit ? { type: NO_AUTH } : null);
    // Những tham số trùng tên, như username, đi theo sang kiểu mới.
    const start = AUTH_KINDS.find((one) => one.type === next)?.start?.(auth ?? {});
    onChange({ ...start, ...(auth ?? {}), type: next });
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
        {type === INHERIT && <FromAbove inherited={inherited ?? null} place={place} />}
        {type === NO_AUTH && (
          <p className={styles.about}>
            {t('Request được gửi đi mà không kèm thông tin đăng nhập nào.')}
          </p>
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
        {t(
          'Chưa folder hay collection nào phía trên đặt xác thực, nên request được gửi đi không kèm thông tin đăng nhập.',
        )}
      </p>
    );
  }
  const { value, from } = inherited;
  const More = panelFor(value.type)?.inherited;
  return (
    <>
      <p className={styles.about}>
        {t('Đang dùng {kind} đặt ở', { kind: authName(value) })}{' '}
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
