import { Cookie, Download, Trash2, Upload } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { useCookieDomain } from '../parts/cookies';
import { Waiting } from '../parts/Waiting';
import { askForCookie } from './AddCookie';
import styles from './CookiesTab.module.css';
import { DomainList } from './DomainList';
import { DomainPane } from './DomainPane';
import { domainFor, domainsOf } from './domains';
import { ScriptAccess } from './ScriptAccess';
import { exportCookies, importCookies, readJar, removeCookies, useJar } from './state';

export function CookiesLabel() {
  return (
    <>
      <Cookie size={14} aria-hidden />
      <span>{t('Kho cookie')}</span>
    </>
  );
}

/** Kho cookie của workspace: tên miền bên trái, cookie của tên miền đang chọn bên phải. */
export function CookiesTab() {
  const { cookies, problem } = useJar();
  useEffect(() => void readJar(), []);
  return (
    <div className={styles.tab}>
      <Toolbar />
      <ScriptAccess />
      {cookies ? (
        <Jar />
      ) : problem ? (
        <EmptyState
          title={t('Chưa đọc được kho cookie')}
          actions={<Button onClick={() => void readJar()}>{t('Thử lại')}</Button>}
        >
          <span className="selectable">{problem}</span>
        </EmptyState>
      ) : (
        <Waiting />
      )}
    </div>
  );
}

function Toolbar() {
  const send = useSettings((settings) => settings.send);
  const cookies = useJar((state) => state.cookies) ?? [];
  return (
    <header className={styles.toolbar}>
      <div className={styles.use}>
        <Checkbox
          label={t('Dùng kho cookie khi gửi')}
          checked={send.useCookies ?? true}
          onChange={(useCookies) => changeSettings({ send: { ...send, useCookies } })}
        />
        <span className={styles.hint}>
          {send.useCookies === false
            ? t('Đang tắt: cookie ở đây không được gửi, cookie mới không được cất.')
            : t('Collection và request có thể đặt riêng.')}
        </span>
      </div>
      <div className={styles.files}>
        <Button size="sm" icon={Upload} onClick={() => void importCookies()}>
          {t('Nhập…')}
        </Button>
        <Button
          size="sm"
          icon={Download}
          disabled={!cookies.length}
          onClick={() => void exportCookies()}
        >
          {t('Xuất…')}
        </Button>
        <Button
          size="sm"
          icon={Trash2}
          disabled={!cookies.length}
          onClick={() => void removeCookies(cookies)}
        >
          {t('Xóa hết')}
        </Button>
      </div>
    </header>
  );
}

function Jar() {
  const cookies = useJar((state) => state.cookies);
  const wanted = useCookieDomain((state) => state.domain);
  const [query, setQuery] = useState('');
  const all = useMemo(() => domainsOf(cookies ?? []), [cookies]);
  const shown = useMemo(() => domainsOf(cookies ?? [], query), [cookies, query]);
  const name = wanted ? domainFor(wanted, all) : all[0]?.name;
  if (!name) {
    return (
      <EmptyState
        icon={Cookie}
        title={t('Kho cookie đang trống')}
        actions={<Button onClick={() => void askForCookie('')}>{t('Thêm cookie')}</Button>}
      >
        {t('Cookie mà server đặt sẽ tự nằm ở đây và được gửi kèm ở những lần sau.')}
      </EmptyState>
    );
  }
  const domain = all.find((one) => one.name === name) ?? { name, cookies: [] };
  return (
    <div className={styles.halves}>
      <DomainList domains={shown} current={name} query={query} onSearch={setQuery} />
      <DomainPane key={name} domain={domain} />
    </div>
  );
}
