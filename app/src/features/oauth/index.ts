import { KeyRound } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { AwsPanel } from './AwsPanel';
import { tokenFixes, tokenRowFixes } from './fixes';
import { InheritedToken } from './InheritedToken';
import { LoginRequestPanel } from './LoginRequestPanel';
import { OAuthPanel } from './OAuthPanel';
import { openTokens } from './tokens/open';
import { TokensLabel, TokensTab } from './tokens/TokensTab';
import { vietnamese } from './vietnamese';

export const oauth: Feature = {
  id: 'oauth',
  vietnamese,
  authPanels: [
    { id: 'oauth2', order: 10, component: OAuthPanel, inherited: InheritedToken },
    { id: 'loginRequest', order: 20, component: LoginRequestPanel, inherited: InheritedToken },
    { id: 'awsv4', order: 30, component: AwsPanel, inherited: InheritedToken },
  ],
  sendFixes: [{ id: 'token', order: 10, steps: tokenFixes, rowSteps: tokenRowFixes }],
  tabs: [
    {
      type: 'tokens',
      component: TokensTab,
      label: TokensLabel,
      name: () => t('Tokens'),
    },
  ],
  commands: [
    {
      id: 'tokens.open',
      title: () => t('View tokens'),
      icon: KeyRound,
      menu: ['view', 325],
      run: () => openTokens(),
    },
  ],
};
