import { Check, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { JsonValue, JwtView, TokenView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useLoaded } from '@/features/parts/useLoaded';
import { formatDate, sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { ValueTree } from '@/ui/ValueTree';
import { Life } from '../Life';
import { RefreshToken } from '../RefreshToken';
import { sourceOf, titleOf } from '../words';
import { removeTokens } from './state';
import styles from './TokensTab.module.css';
import { TokenValues } from './TokenValues';

const moment = (at: number) => formatDate(at, { dateStyle: 'medium', timeStyle: 'medium' });

export function TokenPane({ token }: { token: TokenView }) {
  // The fetch time changes with the value. Other work in the workspace must not re-mask a value being viewed.
  const issue = `${token.id} ${token.obtainedAt}`;
  const { value: details, problem } = useLoaded(issue, () =>
    call('token.details', { id: token.id }),
  );
  const title = titleOf(token);
  const use = () =>
    void attempt(t("Couldn't switch tokens"), () => call('token.use', { id: token.id }));
  return (
    <section aria-label={title} className={styles.pane}>
      <header className={styles.head}>
        <h2 className={styles.title} title={title}>
          {title}
        </h2>
        {token.active ? (
          <Badge tone="info">{t('In use')}</Badge>
        ) : (
          <Button size="sm" icon={Check} onClick={use}>
            {t('Use this token')}
          </Button>
        )}
        {token.canRefresh && <RefreshToken id={token.id} />}
        <Button size="sm" icon={Trash2} onClick={() => void removeTokens([token])}>
          {t('Delete')}
        </Button>
      </header>
      {!token.active && (
        <p className={styles.note}>
          {t(
            'Another token from the same configuration is in use. Choose this one to have requests use it.',
          )}
        </p>
      )}
      <dl className={styles.facts}>
        <Fact name={t('Source')}>{sourceOf(token)}</Fact>
        {token.name && token.name !== title && <Fact name={t('Name')}>{token.name}</Fact>}
        {token.scope && <Fact name="Scope">{token.scope}</Fact>}
        <Fact name={t('Received at')}>{moment(token.obtainedAt)}</Fact>
        <Fact name={t('Expires')}>
          {token.expiresAt !== null && `${moment(token.expiresAt)} `}
          <Life expiresAt={token.expiresAt} />
        </Fact>
      </dl>
      <TokenValues key={issue} token={token} />
      {problem && <Banner kind="error">{sentence(problem)}</Banner>}
      {details?.access && <Decoded title={t('Inside the access token')} jwt={details.access} />}
      {details?.idToken && <Decoded title={t('Inside the ID token')} jwt={details.idToken} />}
      {details && !details.access && (
        <p className={styles.note}>
          {t("This access token isn't a JWT, so there's nothing to read inside.")}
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

/** The claims of a JWT. Times in seconds are also written out as dates. */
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
