import type { ThemeChoice } from '@/engine/api';
import { browserPlatform } from './browser';

export interface PickOptions {
  title: string;
  /** The first folder shown. */
  start?: string | undefined;
}

export interface FileTypes {
  name: string;
  /** File extension, without the dot. */
  extensions: string[];
}

/** A built-in item of the operating system that knows what to do. */
export type SystemItem =
  | 'About'
  | 'Services'
  | 'Hide'
  | 'HideOthers'
  | 'ShowAll'
  | 'Quit'
  | 'Undo'
  | 'Redo'
  | 'Cut'
  | 'Copy'
  | 'Paste'
  | 'SelectAll'
  | 'Fullscreen'
  | 'Minimize'
  | 'Zoom'
  | 'BringAllToFront';

export interface MenuBarItem {
  id: string;
  label: string;
  /** Like `Mod+Shift+P`. */
  shortcut?: string | undefined;
  enabled: boolean;
  run: () => void;
}

export interface MenuBarMenu {
  id: string;
  title: string;
  entries: ('-' | { system: SystemItem; label: string } | MenuBarItem)[];
}

/** An app version newer than the running one. */
export interface AppNews {
  version: string;
  /** What is new, in Markdown. */
  notes: string;
  /** Installed, only waiting to reopen. */
  ready: boolean;
}

/** Why it could not update yet. `detail` is the machine's message, only for digging further. */
export interface UpdateProblem {
  kind: 'offline' | 'untrusted' | 'unsupported' | 'readOnly' | 'denied' | 'busy' | 'other';
  detail: string;
}

/** What has to be asked of the operating system: file pickers, browser, clipboard, notifications. */
export interface Platform {
  /** The macOS close and minimize buttons sit on top of the app's title bar. */
  hasTrafficLights: boolean;
  pickFolder(options: PickOptions): Promise<string | null>;
  pickFiles(options: PickOptions & { many?: boolean; types?: FileTypes[] }): Promise<string[]>;
  pickSavePath(options: PickOptions & { name: string }): Promise<string | null>;
  openExternal(url: string): Promise<void>;
  /**
   * Opens the sign-in page in its own window and stops it as it is about to go to `callback`. Returns that
   * whole address, `null` when the user closes the window. The page inside cannot call any app command.
   * Missing means where the app runs cannot do it, and the user pastes the address by hand.
   */
  openAuthWindow?: (page: { url: string; callback: string }) => Promise<string | null>;
  /**
   * Opens one more window on the workspace in this folder. Missing means where the app runs cannot open more
   * yet.
   */
  openWindow?: (path: string) => Promise<void>;
  /** Closes this window. Missing when the window is the browser's. */
  closeWindow?: () => void;
  /** `s1post://` links and folders the operating system hands to this window. */
  arrivals?: {
    take(): Promise<string[]>;
    /** Says there is something new to take. */
    listen(handler: () => void): void;
  };
  /**
   * The file and folder pickers are the system's: it asks before overwriting, and `reveal` opens the real
   * folder. `false` when the user types the path.
   */
  hasSystemDialogs: boolean;
  /** Opens the folder containing the file in Finder or the file manager. */
  reveal(path: string): Promise<void>;
  copy(text: string): Promise<void>;
  /** The clipboard's text. */
  paste(): Promise<string>;
  /** Zooms the whole interface; `1` is the original size. */
  setZoom(scale: number): void;
  notify(title: string, body: string): Promise<void>;
  /** The user closes the app: it only quits once `save` is done. */
  onClosing(save: () => Promise<void>): void;
  /** Redraws the whole page from scratch. */
  reload(): void;
  /** Toggles the page inspector. Missing when the browser has its own. */
  inspect?: () => void;
  /** Opens the inspector on the displayed page frame. Without it there is no button. */
  inspectVisualizer?: () => void;
  /** The first screen is drawn; only now show the window so users never see it white. */
  ready(): void;
  /** Shows the window while the app is still opening. Missing when the window is the browser's. */
  appear?: () => void;
  /** The window's title is the name of the workspace it has open. */
  setTitle(workspace: string | null): void;
  /** The color of the window frame, file pickers and context menus of the operating system. */
  setTheme(theme: ThemeChoice): void;
  /** The app replaces itself with a new version. Missing in a browser. */
  updates?: {
    /** `null` when already on the latest. */
    check(): Promise<AppNews | null>;
    /**
     * Downloads and installs; `onProgress` receives the percent downloaded. Throws an `UpdateProblem` on
     * failure.
     */
    install(onProgress: (percent: number) => void): Promise<void>;
    /** Saves every window, quits and reopens the new version. */
    restart(): Promise<void>;
  };
  /** The menu bar at the top of the screen on macOS. */
  setMenuBar(menus: MenuBarMenu[]): void;
}

export const platform: Platform = { ...browserPlatform };

export function adoptPlatform(next: Platform): void {
  Object.assign(platform, next);
}
