import { Check, RefreshCw, Trash2 } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import type { JsonValue, JwtView, TokenView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useLoaded } from '@/features/parts/useLoaded';
import { formatDate, sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { ValueTree } from '@/ui/ValueTree';
import { keepFocus } from '../focus';
import { Life } from '../Life';
import { sourceOf, titleOf } from '../words';
import { removeTokens } from './state';
import styles from './TokensTab.module.css';
import { TokenValues } from './TokenValues';

const moment = (at: number) => formatDate(at, { dateStyle: 'medium', timeStyle: 'medium' });

export function TokenPane({ token }: { token: TokenView }) {
  const [busy, setBusy] = useState(false);
  // Lúc lấy đổi theo giá trị. Việc khác trong workspace không được che lại giá trị đang xem.
  const issue = `${token.id} ${token.obtainedAt}`;
  const { value: details, problem } = useLoaded(issue, () =>
    call('token.details', { id: token.id }),
  );
  const title = titleOf(token);
  const refresh = async () => {
    const returnFocus = keepFocus();
    setBusy(true);
    const renewed = await attempt(t('Chưa làm mới được token'), () =>
      call('token.refresh', { id: token.id }),
    );
    setBusy(false);
    returnFocus();
    if (renewed) toast(t('Đã làm mới token'), { kind: 'ok' });
  };
  const use = () =>
    void attempt(t('Chưa đổi được token'), () => call('token.use', { id: token.id }));
  return (
    <section aria-label={title} className={styles.pane}>
      <header className={styles.head}>
        <h2 className={styles.title} title={title}>
          {title}
        </h2>
        {token.active ? (
          <Badge tone="info">{t('Đang dùng')}</Badge>
        ) : (
          <Button size="sm" icon={Check} onClick={use}>
            {t('Dùng token này')}
          </Button>
        )}
        {token.canRefresh && (
          <Button size="sm" icon={RefreshCw} busy={busy} onClick={() => void refresh()}>
            {t('Làm mới')}
          </Button>
        )}
        <Button size="sm" icon={Trash2} onClick={() => void removeTokens([token])}>
          {t('Xóa')}
        </Button>
      </header>
      {!token.active && (
        <p className={styles.note}>
          {t('Có token khác cùng cách lấy đang được dùng. Chọn token này để các request dùng nó.')}
        </p>
      )}
      <dl className={styles.facts}>
        <Fact name={t('Nguồn')}>{sourceOf(token)}</Fact>
        {token.name && token.name !== title && <Fact name={t('Tên')}>{token.name}</Fact>}
        {token.scope && <Fact name="Scope">{token.scope}</Fact>}
        <Fact name={t('Lấy lúc')}>{moment(token.obtainedAt)}</Fact>
        <Fact name={t('Hết hạn')}>
          {token.expiresAt !== null && `${moment(token.expiresAt)} `}
          <Life expiresAt={token.expiresAt} />
        </Fact>
      </dl>
      <TokenValues key={issue} token={token} />
      {problem && <Banner kind="error">{sentence(problem)}</Banner>}
      {details?.access && <Decoded title={t('Bên trong access token')} jwt={details.access} />}
      {details?.idToken && <Decoded title={t('Bên trong ID token')} jwt={details.idToken} />}
      {details && !details.access && (
        <p className={styles.note}>
          {t('Access token này không phải JWT nên không đọc được gì bên trong.')}
        </p>
      )}
    </section>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className={styles.fact}>
      <dt>{name}</dt>
      <dd className="selectable">{children}</dd>
    </div>
  );
}

const TIMES = ['exp', 'iat', 'nbf', 'auth_time'];

/** Các mục của JWT. Giờ ghi bằng giây được viết thêm ra ngày. */
function Decoded({ title, jwt }: { title: string; jwt: JwtView }) {
  const claims = Object.entries((jwt.claims ?? {}) as Record<string, JsonValue>);
  return (
    <section aria-label={title} className={styles.section}>
      <h3 className={styles.label}>{title}</h3>
      <div className={styles.claims}>
        <span className={styles.claim}>header</span>
        <span className="selectable">
          <ValueTree value={jwt.header} />
        </span>
        {claims.map(([name, value]) => (
          <Claim key={name} name={name} value={value} />
        ))}
      </div>
    </section>
  );
}

function Claim({ name, value }: { name: string; value: JsonValue }) {
  const isTime = TIMES.includes(name) && typeof value === 'number' && value < 1e11;
  return (
    <>
      <span className={styles.claim}>{name}</span>
      <span className="selectable">
        <ValueTree value={value} />
        {isTime && <span className={styles.when}>{moment(value * 1000)}</span>}
      </span>
    </>
  );
}
