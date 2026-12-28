import { ListTree, Search } from 'lucide-react';
import { useContext } from 'react';
import { ItemContext } from '@/editor/place';
import type { JsonValue } from '@/engine/api';
import { AuthParams, AuthRow } from '@/features/parts/AuthParams';
import { loginRequest } from '@/features/parts/oauth/kinds';
import { pickRequest } from '@/features/parts/PickRequest';
import { t } from '@/i18n';
import type { AuthPanelProps } from '@/shell/registry';
import { openItem } from '@/state/tabs';
import { nameOf, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { MethodLabel } from '@/ui/Labels';
import { composeAuth } from './compose';
import styles from './LoginRequestPanel.module.css';
import { LoginRequestToken } from './LoginRequestToken';
import { pickSpot } from './PickSpot';

const [, SOURCE, PATH, ...OTHERS] = loginRequest.params;
const WHERE = [SOURCE, PATH].flatMap((param) => param ?? []);
const PLACEHOLDERS: Record<string, string> = {
  body: '$.access_token',
  header: 'X-Auth-Token',
  cookie: 'session',
};

export function LoginRequestPanel({ auth, onChange, variables, place }: AuthPanelProps) {
  const id = useContext(ItemContext);
  const chosen = typeof auth.request === 'string' ? auth.request : '';
  const node = useTree(({ nodes }) => nodes[chosen]);
  const source = String(auth.source ?? 'body');
  const change = (key: string, value: JsonValue) => onChange({ ...auth, [key]: value });
  const shared = { auth, variables, place, onChange: change };

  const pick = async () => {
    const request = await pickRequest({
      title: t('Choose the login request'),
      description: t('The app sends this request first to get a token, then sends yours.'),
      submitLabel: t('Use this request'),
      label: t('Login request'),
      accepts: (one) => one.id !== id,
    });
    if (request) change('request', request);
  };
  const pickPath = async () => {
    const spot = await pickSpot({ title: t('Choose where the token is'), request: chosen });
    if (spot) onChange({ ...auth, source: spot.source, path: spot.path });
  };
  const pickExpiry = async () => {
    const spot = await pickSpot({
      title: t('Choose the expiry field'),
      request: chosen,
      bodyOnly: true,
    });
    if (spot) change('expiresPath', spot.path);
  };
  return (
    <>
      <AuthRow label={t('Login request')}>
        <div className={styles.chosen}>
          {node && (
            <button type="button" className={styles.request} onClick={() => openItem(node.id)}>
              <MethodLabel method={node.method ?? 'GET'} short />
              <span className={styles.name}>{nameOf(node)}</span>
            </button>
          )}
          <Button icon={Search} variant={node ? 'default' : 'primary'} onClick={() => void pick()}>
            {node ? t('Change request') : t('Choose request')}
          </Button>
        </div>
        {chosen && !node && (
          <p className={styles.gone}>{t('The chosen request is no longer in the workspace.')}</p>
        )}
      </AuthRow>
      <AuthParams
        params={WHERE.map((param) =>
          param.key === 'path' ? { ...param, placeholder: PLACEHOLDERS[source] ?? '' } : param,
        )}
        {...shared}
      />
      <Pick label={t('Pick from a sample response')} disabled={!node} onPick={pickPath} />
      <AuthParams params={OTHERS} {...shared}>
        {auth.lifetime === 'field' && (
          <Pick
            label={t('Pick the expiry field from a sample response')}
            disabled={!node}
            onPick={pickExpiry}
          />
        )}
        {node && <LoginRequestToken request={composeAuth(id, auth, place)} />}
      </AuthParams>
    </>
  );
}

interface PickProps {
  label: string;
  disabled: boolean;
  onPick: () => Promise<void>;
}

function Pick({ label, disabled, onPick }: PickProps) {
  return (
    <AuthRow label="">
      <div>
        <Button size="sm" icon={ListTree} disabled={disabled} onClick={() => void onPick()}>
          {label}
        </Button>
      </div>
    </AuthRow>
  );
}
