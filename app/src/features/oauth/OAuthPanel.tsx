import { Building2, ChevronDown, Link2 } from 'lucide-react';
import { useContext, useEffect, useRef, useState } from 'react';
import { ItemContext } from '@/editor/place';
import type { AuthDoc, JsonValue, ProviderView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { AuthParams, AuthRow } from '@/features/parts/AuthParams';
import { grantOf, oauth2 } from '@/features/parts/oauth/kinds';
import { sentence, t } from '@/i18n';
import type { AuthPanelProps } from '@/shell/registry';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { composeAuth } from './compose';
import {
  type Filling,
  filled,
  fillingFrom,
  isDiscovery,
  PROVIDERS,
  type Provider,
  putBack,
} from './providers';
import { TokenCard } from './TokenCard';

const GRANT = oauth2.params.filter(({ key }) => key === 'grant_type');
const FIELDS = oauth2.params.filter(({ key }) => key !== 'grant_type');
const ADDRESSES = ['authUrl', 'accessTokenUrl', 'deviceAuthUrl'];

export function OAuthPanel({ auth, onChange, variables, place }: AuthPanelProps) {
  const id = useContext(ItemContext);
  const request = composeAuth(id, auth, place);
  const latest = useRef(auth);
  latest.current = auth;
  /** Điền sẵn rồi báo, kèm nút trả lại những ô vừa bị thay. */
  const fill = (filling: Filling, before = auth) => {
    onChange(filled(before, filling));
    toast(t('Đã điền các địa chỉ'), {
      kind: 'ok',
      action: {
        label: t('Hoàn tác'),
        run: () => onChange(putBack(latest.current, before, Object.keys(filling))),
      },
    });
  };
  const { discover, busy, problem } = useDiscovery(place, (found, typedIn) =>
    fill(fillingFrom(found), { ...latest.current, ...(typedIn ? { [typedIn]: '' } : {}) }),
  );
  /** Token dán sẵn bị cất đi khi đổi cách lấy, để đổi lại thì còn. */
  const pasted = useRef(auth.accessToken);
  const isManaged = grantOf(auth) !== '';
  const unread = ADDRESSES.find((key) => isDiscovery(String(auth[key] ?? '')));

  const change = (key: string, value: JsonValue) => {
    if (key === 'grant_type') return onChange(withGrant(auth, String(value)));
    onChange({ ...auth, [key]: value });
    if (ADDRESSES.includes(key) && isDiscovery(String(value))) void discover(String(value), key);
  };
  const withGrant = (from: AuthDoc, grant: string): AuthDoc => {
    if (!grant) {
      const { grant_type: _, ...rest } = from;
      return { ...rest, ...(pasted.current ? { accessToken: pasted.current } : {}) } as AuthDoc;
    }
    if (from.accessToken) pasted.current = from.accessToken;
    return { ...withoutToken(from), grant_type: grant };
  };
  const shared = { auth, variables, place, onChange: change };
  return (
    <>
      <AuthParams params={GRANT} {...shared} />
      {isManaged && (
        <AuthRow label={t('Nhà cung cấp')}>
          <div>
            <ProviderMenu
              busy={busy}
              onFill={fill}
              onDiscover={(address) => void discover(address)}
            />
          </div>
          {problem && <Banner kind="error">{problem}</Banner>}
          {unread && (
            <Banner
              kind="info"
              actions={
                <Button
                  size="sm"
                  busy={busy}
                  onClick={() => void discover(String(auth[unread]), unread)}
                >
                  {t('Đọc cấu hình')}
                </Button>
              }
            >
              {t('Mới có địa chỉ cấu hình của nhà cung cấp. Đọc nó để lấy các địa chỉ đăng nhập.')}
            </Banner>
          )}
        </AuthRow>
      )}
      <AuthParams key={isManaged ? 'managed' : 'pasted'} params={FIELDS} {...shared}>
        {isManaged && auth.accessToken ? (
          <Banner
            kind="info"
            actions={
              <Button size="sm" onClick={() => onChange(withGrant(auth, grantOf(auth)))}>
                {t('Để app tự lấy token')}
              </Button>
            }
          >
            {t('Request đang dùng token dán sẵn trong file, không dùng token app lấy.')}
          </Banner>
        ) : null}
        {isManaged && (
          <TokenCard
            auth={auth}
            request={request}
            // Trong lúc chờ token thì các ô khác vẫn sửa được.
            onToken={() => latest.current.accessToken && onChange(withoutToken(latest.current))}
          />
        )}
      </AuthParams>
    </>
  );
}

function withoutToken({ accessToken: _, ...rest }: AuthDoc): AuthDoc {
  return rest as AuthDoc;
}

/** Đọc địa chỉ `.well-known`. */
function useDiscovery(
  place: string | null,
  onFound: (found: ProviderView, typedIn: string | undefined) => void,
) {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const run = useRef(0);
  // Câu trả lời tới khi người dùng đã sang chỗ khác thì không được sửa request nữa.
  useEffect(
    () => () => {
      run.current += 1;
    },
    [],
  );
  /** `typedIn` là ô chứa chính địa chỉ này, nên phải được thay kể cả khi server không khai ô đó. */
  const discover = async (address: string, typedIn?: string) => {
    const mine = ++run.current;
    setBusy(true);
    setProblem(null);
    try {
      const request = composeAuth(null, null, place);
      const found = await call('token.discover', { request, address });
      if (mine === run.current) onFound(found, typedIn);
    } catch (error) {
      if (mine === run.current) setProblem(sentence(errorMessage(error)));
    } finally {
      if (mine === run.current) setBusy(false);
    }
  };
  return { discover, busy, problem };
}

interface MenuProps {
  busy: boolean;
  onFill: (filling: Filling) => void;
  onDiscover: (address: string) => void;
}

function ProviderMenu({ busy, onFill, onDiscover }: MenuProps) {
  const choose = async ({ name, asks, fill }: Provider) => {
    if (!asks) return onFill(fill(''));
    const answer = await ask({
      title: t('Điền sẵn cho {name}', { name }),
      label: asks.label(),
      placeholder: asks.placeholder,
      ...(asks.initial ? { initial: asks.initial } : {}),
      submitLabel: t('Điền'),
    });
    if (answer) onFill(fill(answer));
  };
  const read = async () => {
    const address = await ask({
      title: t('Đọc cấu hình của nhà cung cấp'),
      label: t('Địa chỉ nhà cung cấp'),
      placeholder: 'https://login.example.com/.well-known/openid-configuration',
      submitLabel: t('Đọc'),
    });
    if (address) onDiscover(address);
  };
  return (
    <Menu
      items={[
        ...PROVIDERS.map((provider) => ({
          label: provider.name,
          icon: Building2,
          onSelect: () => void choose(provider),
        })),
        '-',
        { label: t('Đọc từ địa chỉ .well-known…'), icon: Link2, onSelect: () => void read() },
      ]}
    >
      <Button size="sm" busy={busy}>
        {t('Điền sẵn địa chỉ')}
        <ChevronDown size={13} aria-hidden />
      </Button>
    </Menu>
  );
}
