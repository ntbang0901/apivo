import { Monitor, Palette, Scale } from 'lucide-react';
import { useIsSearching } from '@/features/parts/settingSearch';
import { chooseFixed, followSystem } from '@/features/parts/themes';
import { t } from '@/i18n';
import { lookOf } from '@/state/look';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { useSystemKind } from '@/state/theme';
import {
  THEMES,
  type Theme,
  type ThemeKind,
  themeById,
  themeFor,
  themeName,
  themeOr,
} from '@/styles/themes';
import licenses from '@/styles/themes/LICENSES.txt?raw';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Segmented } from '@/ui/Toggle';
import { Block, Group, Line } from '../Line';
import { chooseSlot, keepOneTheme } from '../themes/actions';
import { ThemeGrid } from '../themes/ThemeGrid';
import styles from './pages.module.css';

export function ThemePage() {
  const settings = useSettings();
  const system = useSystemKind();
  const workspace = useSession((state) => state.workspace);
  const isSearching = useIsSearching();
  const follows = settings.theme === 'system';
  const shown = themeFor(settings, system);
  const name = themeName(shown);
  const stored = follows
    ? [settings.dayTheme, settings.nightTheme]
    : [settings.fixedTheme].filter(Boolean);
  return (
    <div className={styles.themes} data-wide>
      <Group>
        <Line
          of="theme"
          hint={
            follows
              ? system === 'light'
                ? t('Your system is in light mode, so the app is using {name}.', { name })
                : t('Your system is in dark mode, so the app is using {name}.', { name })
              : t('Always uses one theme, even when your system switches between light and dark.')
          }
        >
          <Segmented
            size="md"
            label={t('Theme mode')}
            value={follows ? 'follow' : 'one'}
            options={[
              { value: 'one', label: t('Single theme'), icon: Palette },
              { value: 'follow', label: t('Match system'), icon: Monitor },
            ]}
            onChange={(value) => (value === 'follow' ? followSystem() : keepOneTheme())}
          />
        </Line>
      </Group>
      {!isSearching && stored.some((id) => !themeById(id)) && (
        <p className={styles.note}>
          {t(
            'Your settings name a theme this version does not have, so the default theme is used for now.',
          )}
        </p>
      )}
      {!isSearching && workspace && lookOf(workspace)?.accent && (
        <p className={styles.note}>
          {t(
            'This workspace has its own color, which replaces the accent color in the app. The samples below show each theme as it is.',
          )}
        </p>
      )}
      {follows ? (
        <>
          <Slot kind="light" title={t('Day, when your system is light')} />
          <Slot kind="dark" title={t('Night, when your system is dark')} />
        </>
      ) : (
        <Block of="fixedTheme" title={wordsOf(THEMES)}>
          <ThemeGrid label="Theme" themes={THEMES} selected={shown.id} onChoose={chooseFixed} />
        </Block>
      )}
      <Block title={t('Color sources and licenses')}>
        <div>
          <Button icon={Scale} onClick={() => void showLicenses()}>
            {t('Color sources and licenses')}
          </Button>
        </div>
      </Block>
    </div>
  );
}

/** Những chữ tìm ra được một lưới theme. */
const wordsOf = (themes: Theme[]): string =>
  [
    ...themes.map(themeName),
    ...(themes.some(({ highContrast }) => highContrast) ? [t('High contrast')] : []),
  ].join(' ');

function Slot({ kind, title }: { kind: ThemeKind; title: string }) {
  const settings = useSettings();
  const of = kind === 'light' ? 'dayTheme' : 'nightTheme';
  const selected = themeOr(settings[of], kind).id;
  const themes = THEMES.filter((theme) => theme.kind === kind || theme.id === selected);
  return (
    <Block of={of} title={wordsOf(themes)}>
      <h3 className={styles.heading}>{title}</h3>
      <ThemeGrid label={title} themes={themes} selected={selected} onChoose={chooseSlot} />
    </Block>
  );
}

async function showLicenses(): Promise<void> {
  await openDialog((close) => (
    <Dialog title={t('Color sources and licenses')} size="md" onClose={() => close()}>
      <p>
        {t(
          'Some themes use public color palettes released under the MIT license. Text colors were made lighter or darker than the originals so they are easier to read.',
        )}
      </p>
      <pre className={`${styles.license} selectable`}>{licenses}</pre>
    </Dialog>
  ));
}
