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
      <span>{t('Cookie jar')}</span>
    </>
  );
}

/** The workspace's cookie store: domains on the left, cookies of the selected one on the right. */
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
          title={t("Couldn't read the cookie jar")}
          actions={<Button onClick={() => void readJar()}>{t('Try again')}</Button>}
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
          label={t('Use the cookie jar when sending')}
          checked={send.useCookies ?? true}
          onChange={(useCookies) => changeSettings({ send: { ...send, useCookies } })}
        />
        <span className={styles.hint}>
          {send.useCookies === false
            ? t("Off: these cookies aren't sent, and new ones aren't stored.")
            : t('Collections and requests can override this.')}
        </span>
      </div>
      <div className={styles.files}>
        <Button size="sm" icon={Upload} onClick={() => void importCookies()}>
          {t('Import…')}
        </Button>
        <Button
          size="sm"
          icon={Download}
          disabled={!cookies.length}
          onClick={() => void exportCookies()}
        >
          {t('Export…')}
        </Button>
        <Button
          size="sm"
          icon={Trash2}
          disabled={!cookies.length}
          onClick={() => void removeCookies(cookies)}
        >
          {t('Delete all')}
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
        title={t('The cookie jar is empty')}
        actions={<Button onClick={() => void askForCookie('')}>{t('Add cookie')}</Button>}
      >
        {t('Cookies set by servers land here on their own and are sent with later requests.')}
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
