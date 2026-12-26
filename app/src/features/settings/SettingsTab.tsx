import { SearchX, Settings } from 'lucide-react';
import { useState } from 'react';
import { SettingSearch } from '@/features/parts/settingSearch';
import { t } from '@/i18n';
import { contributions, type SettingsPage } from '@/shell/registry';
import { useSettingsPage } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import styles from './SettingsTab.module.css';

export function SettingsTab() {
  const pages = contributions('settings');
  const [current, choose] = useSettingsPage();
  const [query, setQuery] = useState('');
  const isSearching = query.trim() !== '';
  const page = pages.find(({ id }) => id === current) ?? pages[0];
  if (!page) return null;
  const open = (id: string) => {
    setQuery('');
    choose(id);
  };
  return (
    <div className={styles.tab}>
      <div className={styles.frame}>
        <div className={styles.side}>
          <SearchField
            label={t('Tìm cài đặt')}
            value={query}
            onChange={setQuery}
            onKeyDown={(event) => {
              if (event.key !== 'Escape' || !query || event.nativeEvent.isComposing) return;
              event.preventDefault();
              setQuery('');
            }}
          />
          <nav className={styles.pages} aria-label={t('Các trang cài đặt')}>
            {pages.map(({ id, title, icon: Icon }) => (
              <button
                key={id}
                type="button"
                aria-current={!isSearching && id === page.id ? 'page' : undefined}
                className={styles.link}
                onClick={() => open(id)}
              >
                <Icon size={15} aria-hidden />
                {title()}
              </button>
            ))}
          </nav>
        </div>
        {isSearching ? (
          <Results query={query} pages={pages} onOpen={open} onClear={() => setQuery('')} />
        ) : (
          <div className={styles.page}>
            <h2 className={styles.title}>{page.title()}</h2>
            <page.component />
          </div>
        )}
      </div>
    </div>
  );
}

interface ResultsProps {
  query: string;
  pages: SettingsPage[];
  onOpen: (id: string) => void;
  onClear: () => void;
}

/**
 * Mọi trang cùng được vẽ, từng dòng tự ẩn khi không khớp. Trang và nhóm không còn dòng nào thì CSS
 * giấu đi, nên không trang nào phải kê khai riêng những gì tìm được trong nó.
 */
function Results({ query, pages, onOpen, onClear }: ResultsProps) {
  return (
    <div className={`${styles.page} ${styles.results}`}>
      <h2 className={styles.title}>{t('Kết quả cho “{query}”', { query: query.trim() })}</h2>
      {pages.map(({ id, title, component: Page }) => (
        <section key={id} aria-label={title()} className={styles.found}>
          <button type="button" className={styles.where} onClick={() => onOpen(id)}>
            {title()}
          </button>
          <SettingSearch query={query} place={title()}>
            <Page />
          </SettingSearch>
        </section>
      ))}
      <div className={styles.nothing}>
        <EmptyState
          icon={SearchX}
          title={t('Không có cài đặt nào khớp')}
          actions={<Button onClick={onClear}>{t('Thôi tìm')}</Button>}
        >
          {t('Thử một từ khác, ví dụ proxy, font chữ hay lịch sử.')}
        </EmptyState>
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
