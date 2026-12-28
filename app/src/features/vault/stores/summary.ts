import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  LoaderCircle,
  Lock,
  type LucideIcon,
} from 'lucide-react';
import type { Config, KeystoreState } from '@/engine/api';
import { formatDate, t } from '@/i18n';

export type Tone = 'ok' | 'warn' | 'error' | 'plain';

export interface Look {
  icon: LucideIcon;
  tone: Tone;
  text: string;
}

export function stateLook(state: KeystoreState): Look {
  switch (state.type) {
    case 'ready':
      return {
        icon: CircleCheck,
        tone: 'ok',
        text:
          state.until === null
            ? t('Sẵn sàng')
            : t('Sẵn sàng tới {time}', {
                time: formatDate(state.until, { hour: '2-digit', minute: '2-digit' }),
              }),
      };
    case 'signedOut':
      return { icon: CircleDashed, tone: 'warn', text: t('Chưa đăng nhập') };
    case 'noCredentials':
      return { icon: CircleDashed, tone: 'warn', text: t('Chưa điền khóa') };
    case 'signingIn':
      return { icon: LoaderCircle, tone: 'plain', text: t('Đang đăng nhập') };
    case 'failed':
      return { icon: CircleAlert, tone: 'error', text: t('Lần gần nhất bị lỗi') };
    case 'locked':
      return { icon: Lock, tone: 'plain', text: t('Két đang khóa') };
  }
}

/** Kết nối trỏ tới đâu, nói trong một dòng. */
export function whereOf(config: Config): string {
  switch (config.kind) {
    case 'hashiCorp':
      return [config.address, config.namespace].filter(Boolean).join(' · ');
    case 'aws': {
      const keys =
        config.keys.source === 'profile'
          ? t('profile {name}', { name: config.keys.profile || 'default' })
          : config.keys.accessKeyId;
      return [keys, config.region, config.endpoint].filter(Boolean).join(' · ');
    }
    case 'onePassword':
      return config.signIn === 'app'
        ? [t('app 1Password'), config.account].filter(Boolean).join(' · ')
        : 'service account';
    case 'command':
      return config.line;
  }
}
