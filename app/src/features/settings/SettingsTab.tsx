import { SearchX, Settings } from 'lucide-react';
import { type RefObject, useEffect, useRef } from 'react';
import { flash } from '@/editor/place';
import { SettingSearch } from '@/features/parts/settingSearch';
import { t } from '@/i18n';
import { contributions, type SettingsPage } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useHeld } from '@/state/held';
import { isFresh, reached, useTarget } from '@/state/reveal';
import { SETTINGS, useSettingsPage } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import styles from './SettingsTab.module.css';

export function SettingsTab() {
  const pages = contributions('settings');
  const [current, choose] = useSettingsPage();
  const [query, setQuery] = useHeld('settings search', '');
  const box = useRef<HTMLDivElement>(null);
  useWantedRow(box, query, setQuery);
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
            label={t('Search settings')}
            value={query}
            onChange={setQuery}
            onKeyDown={(event) => {
              if (event.key !== 'Escape' || !query || event.nativeEvent.isComposing) return;
              event.preventDefault();
              setQuery('');
            }}
          />
          <nav className={styles.pages} aria-label={t('Settings pages')}>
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
          <div ref={box} className={styles.page}>
            <h2 className={styles.title}>{page.title()}</h2>
            <Safe place={`settings:${page.id}`}>
              <page.component />
            </Safe>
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
 * All pages are drawn, each row hiding itself when it does not match. CSS hides pages and groups with no rows
 * left, so no page has to declare what can be found in it.
 */
function Results({ query, pages, onOpen, onClear }: ResultsProps) {
  return (
    <div className={`${styles.page} ${styles.results}`}>
      <h2 className={styles.title}>{t('Results for “{query}”', { query: query.trim() })}</h2>
      {pages.map(({ id, title, component: Page }) => (
        <section key={id} aria-label={title()} className={styles.found}>
          <button type="button" className={styles.where} onClick={() => onOpen(id)}>
            {title()}
          </button>
          <SettingSearch query={query} place={title()}>
            <Safe place={`settings:${id}`}>
              <Page />
            </Safe>
          </SettingSearch>
        </section>
      ))}
      <div className={styles.nothing}>
        <EmptyState
          icon={SearchX}
          title={t('No matching settings')}
          actions={<Button onClick={onClear}>{t('Stop searching')}</Button>}
        >
          {t('Try another word, such as proxy, font or history.')}
        </EmptyState>
      </div>
    </div>
  );
}

/** The reset button is in the row too, before the control. */
const CONTROLS = ':is(input, button, [tabindex="0"]):not([data-reset], [tabindex="-1"])';

/** The user picked a setting in the command palette: scroll there and focus its control. */
function useWantedRow(
  box: RefObject<HTMLElement | null>,
  query: string,
  setQuery: (query: string) => void,
): void {
  const target = useTarget((state) => (state.target?.id === SETTINGS ? state.target : null));
  useEffect(() => {
    if (!target || !isFresh(target)) return;
    // While searching only matching rows remain, and the wanted one may not be among them.
    if (query) {
      setQuery('');
      return;
    }
    const rows = box.current?.querySelectorAll<HTMLElement>('[data-setting]') ?? [];
    const row = [...rows].find(({ dataset }) => dataset.setting === target.pointer);
    if (!row) return;
    row.scrollIntoView({ block: 'center' });
    row.querySelector<HTMLElement>(CONTROLS)?.focus({ preventScroll: true });
    flash(row);
    reached(target);
  }, [target, box, query, setQuery]);
}

export function SettingsLabel() {
  return (
    <>
      <Settings size={14} aria-hidden />
      <span>{t('Settings')}</span>
    </>
  );
}
