import type { ComponentType } from 'react';
import { create } from 'zustand';
import type { Ask, AskAnswer } from '@/engine/api';

export interface InlineAskProps {
  ask: Ask;
  reply: (answer: AskAnswer) => void;
}

/**
 * The questions an agent's work raises are asked inside its conversation while that is on screen, and in a
 * dialog otherwise.
 */
export const useChatAsks = create<{
  /** The conversation on screen. */
  onScreen: string | null;
  /** How a question of the app is drawn inside a conversation. */
  View: ComponentType<InlineAskProps> | null;
}>(() => ({ onScreen: null, View: null }));

export const isAskedInChat = ({ chat }: Ask): boolean =>
  !!chat && chat === useChatAsks.getState().onScreen;
