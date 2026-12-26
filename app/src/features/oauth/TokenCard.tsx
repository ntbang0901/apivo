import { KeyRound, List, LogIn, RefreshCw } from 'lucide-react';
import { useState } from 'react';
import type { AuthDoc, Compose, TokenView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { needsPerson } from './compose';
import { Life } from './Life';
import { logIn } from './login';
import { cancelLogin } from './logins';
import { useTokenStatus } from './status';
import styles from './TokenCard.module.css';
import { openTokens } from './tokens/open';
import { lifeOf, titleOf } from './words';

interface Props {
  auth: AuthDoc;
  request: Compose;
  /** Vừa có token mới. */
  onToken?: () => void;
}

/** Token đang dùng cho cách lấy này, và nút lấy cái mới. */
export function TokenCard({ auth, request, onToken }: Props) {
  const { status, problem } = useTokenStatus(request);
  const [login, setLogin] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const isPersonal = needsPerson(auth);
  const start = async () => {
    const id = crypto.randomUUID();
    setLogin(id);
    setFailure(null);
    const { state, error } = await logIn(request, id);
    setLogin(null);
    if (state === 'failed') setFailure(error ?? t('Không rõ lý do'));
    if (state !== 'done') return;
    onToken?.();
    toast(t('Đã lấy token'), { kind: 'ok' });
  };
  const token = status?.tokens.find(({ active }) => active) ?? null;
  const blocked = problem ?? status?.problem ?? null;
  const missing = status?.missing ?? [];
  const why = missing.length
    ? t('Chưa có giá trị cho {names}. Kiểm tra môi trường đang chọn.', {
        names: missing.map((name) => `{{${name}}}`).join(', '),
      })
    : blocked && sentence(blocked);
  const canStart = status !== null && !why;
  return (
    <section aria-label={t('Token')} className={styles.card}>
      <div className={styles.line}>
        <KeyRound size={16} aria-hidden className={styles.icon} />
        {token ? (
          <InUse token={token} />
        ) : (
          <span className={styles.none}>
            {why ??
              (isPersonal
                ? t('Chưa có token.')
                : t('Chưa có token. App tự lấy ở lần gửi đầu tiên.'))}
          </span>
        )}
        <div className={styles.actions}>
          {token?.canRefresh && !login && <Refresh token={token} onFail={setFailure} />}
          <Button
            size="sm"
            icon={LogIn}
            variant={token ? 'default' : 'primary'}
            busy={login !== null}
            disabled={!canStart}
            onClick={() => void start()}
          >
            {login ? t('Đang lấy token') : token ? t('Lấy token mới') : t('Lấy token')}
          </Button>
          {login && !isPersonal && (
            <Button size="sm" onClick={() => void cancelLogin(login)}>
              {t('Hủy')}
            </Button>
          )}
          {status && status.tokens.length > 0 && <Others tokens={status.tokens} />}
        </div>
      </div>
      {token && why && <p className={styles.why}>{why}</p>}
      {failure && (
        <Banner kind="error">
          <span className="selectable">{sentence(failure)}</span>
        </Banner>
      )}
    </section>
  );
}

function InUse({ token }: { token: TokenView }) {
  return (
    <>
      <span className={styles.name} title={token.scope ?? undefined}>
        {titleOf(token)}
      </span>
      <Life expiresAt={token.expiresAt} />
    </>
  );
}

function Refresh({ token, onFail }: { token: TokenView; onFail: (why: string | null) => void }) {
  const [busy, setBusy] = useState(false);
  const refresh = async () => {
    setBusy(true);
    onFail(null);
    const renewed = await attempt(t('Chưa làm mới được token'), () =>
      call('token.refresh', { id: token.id }),
    );
    setBusy(false);
    if (renewed) toast(t('Đã làm mới token'), { kind: 'ok' });
  };
  return (
    <Button size="sm" icon={RefreshCw} busy={busy} onClick={() => void refresh()}>
      {t('Làm mới')}
    </Button>
  );
}

/** Chọn token khác cùng cách lấy, hoặc mở danh sách đầy đủ. */
function Others({ tokens }: { tokens: TokenView[] }) {
  const active = tokens.find((token) => token.active);
  if (tokens.length === 1) {
    return (
      <Button size="sm" onClick={() => openTokens(tokens[0]?.id)}>
        {t('Chi tiết')}
      </Button>
    );
  }
  return (
    <Menu
      align="end"
      items={() => [
        { heading: t('Dùng token') },
        ...tokens.map((token) => ({
          label: titleOf(token),
          hint: lifeOf(token.expiresAt, Date.now()).text,
          checked: token.active,
          onSelect: () =>
            void attempt(t('Chưa đổi được token'), () => call('token.use', { id: token.id })),
        })),
        '-',
        {
          label: t('Xem và quản lý token'),
          icon: List,
          onSelect: () => openTokens(active?.id),
        },
      ]}
    >
      <Button size="sm">{t('Token khác')}</Button>
    </Menu>
  );
}
