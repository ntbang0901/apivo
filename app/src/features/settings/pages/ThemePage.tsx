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
                ? t('Máy đang ở chế độ sáng, nên app đang dùng {name}.', { name })
                : t('Máy đang ở chế độ tối, nên app đang dùng {name}.', { name })
              : t('Luôn dùng một theme, kể cả khi máy đổi sáng tối.')
          }
        >
          <Segmented
            size="md"
            label={t('Cách dùng theme')}
            value={follows ? 'follow' : 'one'}
            options={[
              { value: 'one', label: t('Một theme'), icon: Palette },
              { value: 'follow', label: t('Theo máy sáng tối'), icon: Monitor },
            ]}
            onChange={(value) => (value === 'follow' ? followSystem() : keepOneTheme())}
          />
        </Line>
      </Group>
      {!isSearching && stored.some((id) => !themeById(id)) && (
        <p className={styles.note}>
          {t('Cài đặt đang giữ một theme mà bản app này không có, nên tạm dùng theme mặc định.')}
        </p>
      )}
      {!isSearching && workspace && lookOf(workspace)?.accent && (
        <p className={styles.note}>
          {t(
            'Workspace này có màu riêng, nên màu nhấn trên app lấy theo màu đó. Các mẫu dưới là màu gốc của theme.',
          )}
        </p>
      )}
      {follows ? (
        <>
          <Slot kind="light" title={t('Ban ngày, khi máy ở chế độ sáng')} />
          <Slot kind="dark" title={t('Ban đêm, khi máy ở chế độ tối')} />
        </>
      ) : (
        <Block of="fixedTheme" title={wordsOf(THEMES)}>
          <ThemeGrid label="Theme" themes={THEMES} selected={shown.id} onChoose={chooseFixed} />
        </Block>
      )}
      <Block title={t('Nguồn màu và giấy phép')}>
        <div>
          <Button icon={Scale} onClick={() => void showLicenses()}>
            {t('Nguồn màu và giấy phép')}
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
    ...(themes.some(({ highContrast }) => highContrast) ? [t('Tương phản cao')] : []),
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
    <Dialog title={t('Nguồn màu và giấy phép')} size="md" onClose={() => close()}>
      <p>
        {t(
          'Một số theme dùng bảng màu công khai, phát hành theo giấy phép MIT. Màu chữ đã được chỉnh độ sáng so với bản gốc để dễ đọc hơn.',
        )}
      </p>
      <pre className={`${styles.license} selectable`}>{licenses}</pre>
    </Dialog>
  ));
}
