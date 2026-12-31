import type { LucideIcon } from 'lucide-react';
import type { ComponentType } from 'react';
import { addTextActions, type TextAction } from '@/editor/textActions';
import type {
  AuthDoc,
  Compose,
  Doc,
  HistoryEntry,
  Kind,
  RequestDoc,
  RunConfig,
  SearchHit,
  SearchPlace,
  SendReport,
  TreeNode,
  VisibleVariable,
} from '@/engine/api';
import { addVietnamese, type Dictionary } from '@/i18n';
import { useSession } from '@/state/session';
import type { TabData } from '@/state/tabs';
import type { MenuAction, MenuEntry } from '@/ui/Menu';

/** The name is a function because language can change while the app runs. */
type Text = () => string;

export type MenuName = 'app' | 'file' | 'request' | 'view' | 'window' | 'help';

/** Something users can do by shortcut, command palette or menu. */
export interface Command {
  id: string;
  title: Text;
  /** Like `Mod+Shift+P`. Users can change it in Settings. */
  shortcut?: string;
  icon?: LucideIcon;
  /** Not shown in the command palette, for example switching to the third tab. */
  hidden?: boolean;
  /** Usable with no workspace open. */
  anywhere?: boolean;
  /** Usable while a dialog is waiting for an answer. */
  inDialogs?: boolean;
  /** Holding the key still runs it once. */
  once?: boolean;
  /**
   * The position on the macOS menu bar: menu name then order. Two commands differing in the hundreds get a
   * separator.
   */
  menu?: [menu: MenuName, order: number];
  enabled?: () => boolean;
  run: () => unknown;
  /** Previews the result while the palette points at this row. Returns the function putting it back. */
  preview?: () => () => void;
}

export interface SidebarView {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  /** `section` is a collapsible section of the Items tab, `tab` is its own icon on the top row. */
  place: 'section' | 'tab';
  /** Missing when the section has no sidebar list yet; its header then calls `run`. */
  component?: ComponentType;
  run?: () => unknown;
  /** The note at the right of a collapsed header, when there is something worth knowing. */
  note?: ComponentType;
  /** A collapsed header shows how many rows match the filter text. */
  useMatches?: (query: string) => number;
}

/** A kind of tab in the main area. */
export interface TabKind {
  type: string;
  component: ComponentType<{ tab: TabData }>;
  /** The icon and name shown on the tab. */
  label: ComponentType<{ tab: TabData }>;
  /** The name as text, for searching the tab list. */
  name?: (tab: TabData) => string;
  menu?: (tab: TabData) => MenuEntry[];
  /** Asks before these tabs close. Returns `false` to keep them. */
  leave?: (tabs: TabData[]) => Promise<boolean>;
}

interface SidePanelBase {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  accepts: (tab: TabData | null) => boolean;
  /** The name at the panel top, when it needs to say more than `title`, the icon's name. */
  heading?: Text;
}

interface TabPanel extends SidePanelBase {
  anywhere?: false;
  component: ComponentType<{ tab: TabData }>;
  /** Beside the panel name, for example a search box. */
  tools?: ComponentType<{ tab: TabData }>;
}

/**
 * A section that does not talk about the open tab: it shows with no tab too, and switching tabs keeps
 * what it holds.
 */
interface AnywherePanel extends SidePanelBase {
  anywhere: true;
  component: ComponentType<{ tab: TabData | null }>;
  tools?: ComponentType<{ tab: TabData | null }>;
}

/** The right panel says more about what is open: code, documentation, information. */
export type SidePanel = TabPanel | AnywherePanel;

/** The panel pulled up from the bottom of the window. */
export interface Drawer {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  component: ComponentType;
  /** Hides the section, for example when the user turned its feature off. */
  useShown?: () => boolean;
}

/** A section of the request editor, response pane, or collection and folder editor. */
export interface EditorSection {
  id: string;
  title: Text;
  order: number;
  component: ComponentType<{ id: string }>;
  icon?: LucideIcon;
  /** The section open when the user chose nothing. With none marked it is the first. */
  first?: boolean;
  /**
   * The parts of the document edited in this section, like `headers`, so search results open the right one.
   */
  holds?: string[];
  /**
   * Which item kinds the section is for. Missing, a request editor section is only for HTTP requests, while a
   * collection and folder section is for both.
   */
  accepts?: (kind: Kind) => boolean;
  /**
   * The section shows only when there is something to see, for example a script-built chart. Missing means
   * always shown.
   */
  useShown?: (id: string) => boolean;
  /** A count, short text or small dot beside the section name. */
  useMark?: (id: string) => number | string | boolean;
  /** The section reports a problem, so the figure beside its name is colored as an error. */
  useFailing?: (id: string) => boolean;
  /** The short name the section keeps standing alone when the row is narrow and sections are collapsed. */
  brief?: Text;
  /** Present so the row does not rearrange, but not openable yet: the explanation shows on hover. */
  notYet?: Text;
  /** Not on the section row but a button on this section's second row. */
  under?: string;
}

/** A leaf item kind of a collection, declared by the feature that can edit it. */
export interface ItemKind {
  kind: Kind;
  title: Text;
  /** The short label in the tree, on tabs and in search results. */
  label: string;
  blank: () => Doc;
  /** Switching from an unsaved HTTP request. Missing means it cannot be switched. */
  from?: (request: RequestDoc) => Doc;
  /** The editor's main action: send, connect, call. */
  go: {
    title: (id: string) => string;
    enabled: (id: string) => boolean;
    run: (id: string) => unknown;
  };
  stop: { enabled: (id: string) => boolean; run: (id: string) => unknown };
  /** A mark beside the tab name, for example holding a connection. */
  tabMark?: ComponentType<{ id: string }>;
  /** An unsaved item was just saved and has a new ID, and its running work follows. */
  moved?: (from: string, to: string) => void;
  /** The message when a `url` typed in another kind really belongs to this one. `null` when not. */
  claims?: (url: string) => string | null;
}

export interface SettingsPage {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  component: ComponentType;
  /**
   * The names of the rows on the page, so the command palette can find each. A row on the page must carry
   * exactly this name in `data-setting`.
   */
  rows?: () => string[];
  /** Words that also find this row but are not on screen. */
  words?: (row: string) => string;
}

export interface StatusItem {
  id: string;
  side: 'left' | 'right';
  order: number;
  /** The name in the list choosing which entries show on the bar. */
  title?: Text;
  component: ComponentType;
}

/** Something that can be created from the plus button and from an empty pane. */
export interface Creator {
  id: string;
  title: Text;
  icon: LucideIcon;
  order: number;
  /** The short name of a request kind. The new menu groups these under Request. */
  requestKind?: string;
  /** Other words that also find this entry in the new menu. */
  keywords?: string;
  /** A command doing the same, to show its shortcut. */
  command?: string;
  run: () => unknown;
}

/** An entry added to an item's menu in the tree, shared by tree, tab and editor. */
export interface ItemMenu {
  id: string;
  order: number;
  /** Return an empty list when it does not apply to these items. */
  entries: (nodes: TreeNode[]) => MenuEntry[];
}

/** Where the example menu is opened from, to not repeat what is already there. */
export interface ExampleMenuPlace {
  hasTryButton?: boolean;
}

/** An entry added to the menu of the examples selected in a request. */
export interface WorkspaceMenu {
  id: string;
  order: number;
  /** `current`: the workspace open in this window. */
  entries: (current: boolean) => MenuEntry[];
}

export interface ExampleMenu {
  id: string;
  order: number;
  entries: (request: string, ids: string[], place?: ExampleMenuPlace) => MenuEntry[];
}

/** An entry added to the menu of the sends selected in history. */
export interface SendMenu {
  id: string;
  order: number;
  entries: (sends: HistoryEntry[]) => MenuAction[];
}

/** Entries at the top of the menu beside the Send button. Takes the request ID. */
export interface SendButtonMenu {
  id: string;
  order: number;
  /** Return an empty list when it does not apply. */
  entries: (id: string) => MenuEntry[];
}

/** An entry added to the response pane menu. */
export interface ResponseMenu {
  id: string;
  order: number;
  /** Takes the request ID and the result shown. Return an empty list when it does not apply. */
  entries: (id: string, report: SendReport) => MenuEntry[];
}

/** A part inserted into the response pane. Takes the request ID; with nothing to say it renders `null`. */
export interface ResponsePart {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
  /** Which end of the toolbar. Missing means the right. */
  side?: 'left' | 'right';
}

/** Takes the place of the suggestions of the empty response pane, when the feature has something better. */
export interface ResponsePlaceholder extends ResponsePart {
  /**
   * `null` while unknown: the pane stays blank for a moment rather than flash suggestions and replace them.
   */
  useShown: (id: string) => boolean | null;
}

/** A separate editor for one part of an item, in a different tab from the item. */
export interface PartEditor {
  id: string;
  /** Whether that editor holds this place. `pointer` is the field's address in the item. */
  holds: (kind: Kind, pointer: string) => boolean;
  /** Opens the editor. Returns the ID of the item it edits, since a linked item is edited in its original. */
  open: (id: string, pointer: string, options: { preview: boolean }) => string | null;
}

/** What can be fixed at once when a send fails, shown as a button under the error. */
export interface FixStep {
  label: string;
  /** This is something that must be done; just sending again still fails. */
  primary?: boolean;
  run: () => void;
}

/** A failed row of a collection run; after fixing, rerun that row. */
export interface RowRedo {
  run: () => Promise<unknown>;
  /** This row's request, in the run's environment. */
  compose: () => Promise<Compose>;
}

export interface SendFix {
  id: string;
  order: number;
  /** Return an empty list when it cannot help with this error. */
  steps: (id: string, report: SendReport) => FixStep[];
  rowSteps?: (report: SendReport, row: RowRedo) => FixStep[];
}

export interface AuthPanelProps {
  auth: AuthDoc;
  onChange: (auth: AuthDoc) => void;
  variables: VisibleVariable[];
  /** The item holding the place being edited, to find variables and store secret ones. */
  place: string | null;
}

/** A dedicated editor for one authorization type, when a few fields are not enough. */
export interface AuthPanel {
  /** The authorization type, for example `oauth2`. */
  id: string;
  order: number;
  component: ComponentType<AuthPanelProps>;
  /** Shown on requests inheriting this type from a parent. */
  inherited?: ComponentType<{ auth: AuthDoc; place: string | null }>;
}

/**
 * Takes files dragged in from outside anywhere in the window, where what is under the pointer does not take
 * them.
 */
export interface FileDrop {
  id: string;
  order: number;
  /** Whether it takes them now, for example not while another dialog waits for an answer. */
  accepts: () => boolean;
  /** The words laid over the window while dragging. */
  overlay: ComponentType;
  /** `DataTransfer` is only readable during the call, so take the files out before awaiting anything. */
  take: (data: DataTransfer) => unknown;
}

/** A line of the facts at the top of the environment editor. */
export interface EnvironmentFact {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
}

/**
 * A kind of place workspace search reads. A new item kind declares itself here, along with its `Searchable`
 * part in the engine.
 */
export interface SearchPlaceInfo {
  id: SearchPlace;
  /** The name in the filter. */
  title: Text;
  order: number;
  /** Says where the match is, for example `Header · Authorization`. */
  describe: (hit: Pick<SearchHit, 'place' | 'pointer' | 'names' | 'line'>) => string[];
}

/** A row the command palette builds from the text just typed or pasted. */
export interface TypedRow {
  title: string;
  detail?: string;
  icon: LucideIcon;
  /** What Enter does, shown at the foot of the palette. */
  action: string;
  /** Certainly what the user wants, so it stands above every found row. */
  first: boolean;
  /** Missing when the intent is understood but cannot be done yet; `detail` then says why. */
  run?: () => unknown;
}

/** Recognizes a kind of text pasted into the palette, for example a web address. Returns `null` otherwise. */
export interface PaletteReader {
  id: string;
  order: number;
  read: (text: string) => TypedRow | null | Promise<TypedRow | null>;
}

/** The last row of the palette, for someone who has not found what they need. */
export interface PaletteFallback {
  id: string;
  order: number;
  icon: LucideIcon;
  title: (text: string) => string;
  run: (text: string) => unknown;
}

/** A part added to the editor. Takes the open item's ID. */
export interface Extra {
  id: string;
  order: number;
  component: ComponentType<{ id: string }>;
}

/** A part added at the end of the configuration of a multi-request run. */
export interface RunOption {
  id: string;
  order: number;
  component: ComponentType<{
    /** IDs of the things being run. */
    targets: string[];
    config: RunConfig;
    onChange: (change: Partial<RunConfig>) => void;
  }>;
}

/** A part that stands on its own, tied to no item. */
export interface Part {
  id: string;
  order: number;
  component: ComponentType;
}

/** The try-it field, shown on the welcome screen and at the last introduction step. */
export interface TryPart {
  id: string;
  order: number;
  component: ComponentType<{
    /** The prefilled address. */
    initial?: string;
    /** Called once the request has been opened in the app. */
    onSent?: () => void;
  }>;
}

/** A way of running many requests. With two or more the user chooses at the top of the configuration. */
export interface RunWay {
  id: string;
  title: Text;
  order: number;
  /** This way's own configuration fields. Takes the run tab's ID. */
  options: ComponentType<{ id: string }>;
  run: (tab: string, what: { targets: string[]; config: RunConfig }) => unknown;
}

/** Where data rows for iterations come from, besides files. */
export interface RunSource {
  id: string;
  title: Text;
  /** Whether this configuration takes its data from here. */
  uses: (config: RunConfig) => boolean;
  component: ComponentType<{
    config: RunConfig;
    change: (patch: Partial<RunConfig>) => void;
    /** The number of rows there will be, `null` while unknown. */
    onRows: (rows: number | null) => void;
  }>;
}

/** A part added to the title bar, left or right of the search box. */
export interface TitleItem {
  id: string;
  side: 'left' | 'right';
  order: number;
  component: ComponentType;
}

/** A part at the end of the top right group's tab row. */
export interface TabTool {
  id: string;
  order: number;
  component: ComponentType;
}

/** A line in the status bar's Tools menu, for things needed only now and then. */
export interface ToolEntry {
  id: string;
  order: number;
  title: Text;
  icon: LucideIcon;
  run: () => unknown;
  /** A command doing the same, to show its shortcut and know when it is unavailable. */
  command?: string;
  /** Small text beside the name, for example that this is turned off. */
  note?: () => string | undefined;
}

/** Checks what is about to be committed, for example finding hardcoded secrets in files. */
export interface CommitCheck {
  id: string;
  order: number;
  /**
   * `keys` are the items about to be committed. Returns `false` to not commit. `quiet` is an automatic run
   * nobody is watching.
   */
  allows: (keys: string[], quiet?: boolean) => Promise<boolean>;
  /**
   * Says things in the Git panel about what is about to be committed. `reads` increments when files may have
   * changed.
   */
  component?: ComponentType<{ keys: string[]; reads: number }>;
}

/** Everything a feature contributes to the window. The window frame knows no feature by name. */
export interface Feature {
  id: string;
  vietnamese?: Dictionary;
  /** A part right under the app name on the welcome screen, with no workspace open. */
  welcome?: TryPart[];
  /** A part always rendered, even with no workspace, like the first-run introduction. */
  hosts?: Part[];
  commands?: Command[];
  sidebar?: SidebarView[];
  /** The top row of the Items tab, above the collapsible sections. */
  sidebarHead?: Part[];
  tabs?: TabKind[];
  sidePanels?: SidePanel[];
  drawers?: Drawer[];
  itemKinds?: ItemKind[];
  requestSections?: EditorSection[];
  responseSections?: EditorSection[];
  /** A section of the collection and folder editor. */
  groupSections?: EditorSection[];
  settings?: SettingsPage[];
  status?: StatusItem[];
  title?: TitleItem[];
  tabTools?: TabTool[];
  tools?: ToolEntry[];
  creators?: Creator[];
  itemMenus?: ItemMenu[];
  /** An entry added to a dataset's menu in the Data sidebar. */
  datasetMenus?: ItemMenu[];
  responseMenus?: ResponseMenu[];
  exampleMenus?: ExampleMenu[];
  /** An entry added to a workspace's menu in every list. */
  workspaceMenus?: WorkspaceMenu[];
  sendMenus?: SendMenu[];
  sendButtonMenus?: SendButtonMenu[];
  partEditors?: PartEditor[];
  /** A banner right above the content being edited. */
  editorNotices?: Extra[];
  /** A small mark on the tree row of an item. */
  itemMarks?: Extra[];
  /** A button beside the sections of the collection and folder editor. */
  groupTools?: Extra[];
  runWays?: RunWay[];
  runSources?: RunSource[];
  runOptions?: RunOption[];
  /** A banner above the response content, shown even with no response. */
  responseNotices?: ResponsePart[];
  /** Something to do while the response pane is empty. */
  emptyResponses?: ResponsePart[];
  responsePlaceholders?: ResponsePlaceholder[];
  /** A button beside the response status. */
  responseTools?: ResponsePart[];
  sendFixes?: SendFix[];
  authPanels?: AuthPanel[];
  fileDrops?: FileDrop[];
  commitChecks?: CommitCheck[];
  environmentFacts?: EnvironmentFact[];
  searchPlaces?: SearchPlaceInfo[];
  paletteReaders?: PaletteReader[];
  paletteFallbacks?: PaletteFallback[];
  /** An action on text selected in inputs that accept `{{variables}}`. */
  textActions?: TextAction[];
  /** Editors for each item kind of the tree. */
  editors?: Partial<Record<Kind, ComponentType<{ id: string }>>>;
}

type ListKey = {
  [K in keyof Feature]-?: NonNullable<Feature[K]> extends unknown[] ? K : never;
}[keyof Feature];
type ItemOf<K extends ListKey> = NonNullable<Feature[K]>[number];

const features: Feature[] = [];

export function register(...list: Feature[]): void {
  for (const feature of list) {
    if (features.some(({ id }) => id === feature.id)) continue;
    features.push(feature);
    if (feature.vietnamese) addVietnamese(feature.vietnamese);
    if (feature.textActions) addTextActions(feature.textActions);
  }
}

/** Gathers one kind of contribution from every feature, by `order` if present. */
export function contributions<K extends ListKey>(kind: K): ItemOf<K>[] {
  const all = features.flatMap((feature) => (feature[kind] ?? []) as ItemOf<K>[]);
  const order = (item: ItemOf<K>) => ('order' in item ? item.order : 0);
  return all.toSorted((a, b) => order(a) - order(b));
}

/** Each feature contributes a group, groups separated by a divider. */
const grouped = (groups: MenuEntry[][]): MenuEntry[] =>
  groups.flatMap((group) => (group.length ? ['-' as const, ...group] : []));

export function itemMenu(nodes: TreeNode[]): MenuEntry[] {
  return grouped(contributions('itemMenus').map(({ entries }) => entries(nodes)));
}

export function workspaceExtras(current: boolean): MenuEntry[] {
  return grouped(contributions('workspaceMenus').map(({ entries }) => entries(current)));
}

export function datasetMenu(node: TreeNode): MenuEntry[] {
  return grouped(contributions('datasetMenus').map(({ entries }) => entries([node])));
}

/** The rows one feature contributes to the tree menu, for a button that needs just those. */
export const itemEntries = (id: string, nodes: TreeNode[]): MenuEntry[] =>
  contributions('itemMenus')
    .filter((menu) => menu.id === id)
    .flatMap(({ entries }) => entries(nodes));

export function responseMenu(id: string, report: SendReport): MenuEntry[] {
  // Standing alone in a menu, it needs no divider at the top.
  return grouped(contributions('responseMenus').map(({ entries }) => entries(id, report))).slice(1);
}

export function exampleMenu(request: string, ids: string[], place?: ExampleMenuPlace): MenuEntry[] {
  return grouped(contributions('exampleMenus').map(({ entries }) => entries(request, ids, place)));
}

export const sendMenu = (sends: HistoryEntry[]): MenuAction[] =>
  contributions('sendMenus').flatMap(({ entries }) => entries(sends));

export const itemKindOf = (kind: Kind | undefined): ItemKind | undefined =>
  contributions('itemKinds').find((one) => one.kind === kind);

/** The sections of the editor or response pane this item kind can use. */
export const sectionsFor = (
  point: 'requestSections' | 'responseSections',
  kind: Kind,
): EditorSection[] =>
  contributions(point).filter(({ accepts }) => accepts?.(kind) ?? kind === 'request');

export function editorFor(kind: Kind): ComponentType<{ id: string }> | undefined {
  return features.map((feature) => feature.editors?.[kind]).find(Boolean);
}

export function findCommand(id: string): Command | undefined {
  return contributions('commands').find((command) => command.id === id);
}

/** A command that can do its job right now. */
export const isUsable = ({ anywhere = false, enabled }: Command): boolean =>
  (anywhere || useSession.getState().phase === 'open') && (enabled?.() ?? true);

export function runCommand(id: string): void {
  const command = findCommand(id);
  if (command && isUsable(command)) command.run();
}
