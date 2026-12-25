import { Settings } from 'lucide-react';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { useSettingsPage } from '@/state/settingsPage';
import styles from './SettingsTab.module.css';

export function SettingsTab() {
  const pages = contributions('settings');
  const [current, choose] = useSettingsPage();
  const page = pages.find(({ id }) => id === current) ?? pages[0];
  if (!page) return null;
  const Page = page.component;
  return (
    <div className={styles.tab}>
      <nav className={styles.pages} aria-label={t('Các trang cài đặt')}>
        {pages.map(({ id, title, icon: Icon }) => (
          <button
            key={id}
            type="button"
            aria-current={id === page.id ? 'page' : undefined}
            className={styles.link}
            onClick={() => choose(id)}
          >
            <Icon size={15} aria-hidden />
            {title()}
          </button>
        ))}
      </nav>
      <div className={styles.page}>
        <h2 className={styles.title}>{page.title()}</h2>
        <Page />
      </div>
    </div>
  );
}

export function SettingsLabel() {
  return (
    <>
      <Settings size={14} aria-hidden />
      <span>{t('Cài đặt')}</span>
    </>
  );
}
