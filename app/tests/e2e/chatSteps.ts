import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import type { Language } from '../../src/engine/api';
import { test as base, expect } from './app';
import { type Bridge, startBridge } from './bridge';

// Every agent is the fake one, so the test needs none installed and finds none of the user's.
export const fakeAgentBridge = async (
  { language }: { language: Language | '' },
  use: (bridge: Bridge) => Promise<void>,
) => {
  const agent = join(import.meta.dirname, 'fakeAgent.mjs');
  const bridge = await startBridge(undefined, { language, flags: ['--agent', agent] });
  await use(bridge);
  await bridge.stop();
};

export const test = base.extend({ bridge: fakeAgentBridge });

export async function openChat(page: Page): Promise<Locator> {
  await page.keyboard.press('ControlOrMeta+Alt+KeyI');
  const panel = page.getByRole('complementary', { name: 'AI chat' });
  await expect(panel.getByRole('button', { name: 'Agent: Codex' })).toBeVisible();
  return panel;
}

export const field = (panel: Locator) => panel.getByRole('textbox', { name: /^Message to/ });

/** One step per line, which the fake agent follows. */
export async function say(panel: Locator, ...steps: string[]): Promise<void> {
  await field(panel).fill(steps.join('\n'));
  // Without its text the message is never sent, and what fails later would not say why.
  await expect(field(panel)).toHaveValue(steps.join('\n'));
  await field(panel).press('Enter');
}

export const conversation = (panel: Locator) => panel.getByRole('region', { name: 'Conversation' });

/** Answers a question of the app in the conversation. One ignores answers given as it comes up. */
export async function answerInChat(panel: Locator, name: string): Promise<void> {
  const button = panel.getByRole('button', { name, exact: true });
  await expect(button).toBeVisible();
  await panel.page().waitForTimeout(600);
  await button.click();
}
