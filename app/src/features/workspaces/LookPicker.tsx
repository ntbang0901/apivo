import { useState } from 'react';
import type { Look, WorkspaceInfo } from '@/engine/api';
import { t } from '@/i18n';
import { writeLater } from '@/state/later';
import { lookOf } from '@/state/look';
import { paintWorkspace, workspaceTitle } from '@/state/session';
import { useSettings } from '@/state/settings';
import { colorsFor, looksLikeDanger, wearLook } from '@/styles/look';
import { otherKind, type Theme, themeFor, themeOr } from '@/styles/themes';
import { Button } from '@/ui/Button';
import { Segmented } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './LookPicker.module.css';
import { LookSample } from './LookSample';
import { Swatches } from './Swatches';

const PLAIN: Look = { accent: '', tint: 'none' };
/** Kéo trong bảng màu của hệ điều hành thì mỗi giây có hàng chục màu. */
const DELAY = 250;

/** Màu nhấn, độ phủ nền, và ai thấy màu đó. */
export function LookPicker({ workspace }: { workspace: WorkspaceInfo }) {
  const { id, ownLook, sharedLook } = workspace;
  const [trying, setTrying] = useState<Look | null>(null);
  const [place, setPlace] = useState<'own' | 'shared' | null>(null);
  const isShared = (place ?? (sharedLook && !ownLook ? 'shared' : 'own')) === 'shared';
  const themes = useSampleThemes();
  const look = trying ?? lookOf(workspace) ?? PLAIN;

  const paint = (next: Look | null, shared: boolean) => {
    const shown = next ?? (shared ? null : sharedLook) ?? PLAIN;
    setTrying(shown);
    wearLook(shown);
    writeLater(`workspace look ${id}`, DELAY, async () => {
      try {
        await paintWorkspace(next, shared);
      } catch (error) {
        toastError(t('Chưa đổi được màu'), error);
        wearLook(lookOf(workspace));
      }
      setTrying((now) => (now === shown ? null : now));
    });
  };
  const choose = (accent: string) => {
    if (accent) return paint({ accent, tint: look.accent ? look.tint : 'soft' }, isShared);
    // Màu chung vẫn còn trong file, nên máy này phải nhớ là mình không muốn dùng nó.
    paint(!isShared && sharedLook ? PLAIN : null, isShared);
  };
  const move = (next: 'own' | 'shared') => {
    setPlace(next);
    if (look.accent) paint(look, next === 'shared');
  };

  return (
    <div className={styles.picker}>
      <Swatches accent={look.accent} onChoose={choose} />
      {look.accent && (
        <>
          <Notes accent={look.accent} themes={themes} />
          <div className={styles.line}>
            <span>{t('Phủ màu lên nền')}</span>
            <Segmented
              label={t('Phủ màu lên nền')}
              size="md"
              value={look.tint}
              options={[
                { value: 'none', label: t('Không§phủ màu') },
                { value: 'soft', label: t('Nhẹ') },
                { value: 'strong', label: t('Đậm') },
              ]}
              onChange={(tint) => paint({ ...look, tint }, isShared)}
            />
          </div>
          <div className={styles.samples}>
            {themes.map((theme) => (
              <LookSample
                key={theme.id}
                look={look}
                theme={theme}
                name={workspaceTitle(workspace)}
              />
            ))}
          </div>
          <div className={styles.line}>
            <span>{t('Ai thấy màu này')}</span>
            <Segmented
              label={t('Ai thấy màu này')}
              size="md"
              value={isShared ? 'shared' : 'own'}
              options={[
                { value: 'own', label: t('Chỉ máy này') },
                { value: 'shared', label: t('Mọi người mở workspace') },
              ]}
              onChange={move}
            />
          </div>
        </>
      )}
      {ownLook && sharedLook && (
        <div className={styles.line}>
          <span className={styles.note}>
            {t('Workspace còn có màu chung trong s1post.yaml, máy này đang không dùng nó.')}
          </span>
          <Button
            size="sm"
            onClick={() => {
              setPlace(null);
              paint(null, false);
            }}
          >
            {t('Dùng màu chung')}
          </Button>
        </div>
      )}
    </div>
  );
}

/** Một theme sáng và một theme tối, ưu tiên những theme người dùng đang chọn. */
function useSampleThemes(): Theme[] {
  const settings = useSettings();
  if (settings.theme === 'system') {
    return [themeFor(settings, 'light'), themeFor(settings, 'dark')];
  }
  const own = themeFor(settings, settings.theme);
  const other = themeOr(own.pair ?? '', otherKind(own.kind));
  return own.kind === 'light' ? [own, other] : [other, own];
}

function Notes({ accent, themes }: { accent: string; themes: Theme[] }) {
  const isShifted = themes.some(
    (theme) => colorsFor({ accent, tint: 'none' }, theme).accent !== accent,
  );
  return (
    <>
      {looksLikeDanger(accent) && (
        <p className={styles.danger}>
          {t('Màu này gần với đỏ của lỗi và của môi trường chạy thật, nên dễ nhìn nhầm.')}
        </p>
      )}
      {isShifted && (
        <p className={styles.note}>
          {t(
            'App chỉnh độ sáng của màu này cho từng theme để chữ luôn đọc được, như hai mẫu dưới.',
          )}
        </p>
      )}
    </>
  );
}
