import { createContext, useContext, type ReactNode } from 'react';

/**
 * What the desktop offers beyond the engine: native file dialogs and handing
 * a URL or folder to the system. Each capability is optional; screens offer
 * the matching control only when it exists (e.g. a typed path instead of a
 * native dialog in the browser build).
 */
export interface DesktopHost {
  /** Native "save as"; `null` when the user cancels. */
  readonly pickSavePath?: (suggestedName: string) => Promise<string | null>;
  /** Native "open"; `null` when the user cancels. */
  readonly pickOpenPath?: () => Promise<string | null>;
  /** Native multi-select file picker starting in `startIn` (home when `null`); `null` when cancelled. */
  readonly pickFiles?: (startIn: string | null) => Promise<string[] | null>;
  /** Native multi-select folder picker starting in `startIn` (home when `null`); `null` when cancelled. */
  readonly pickFolders?: (startIn: string | null) => Promise<string[] | null>;
  /** Open a web page in the user's browser. */
  readonly openUrl?: (url: string) => Promise<void>;
  /** Show a file or folder in the file manager. */
  readonly revealPath?: (path: string) => Promise<void>;
  /** Ask to show notifications (Android 13+) unless already allowed; a refusal changes nothing else. */
  readonly askNotifications?: () => Promise<void>;
  /** Pop up a phone notification in Carrova's own small window, which loads `index.html?{query}`. */
  readonly showNotePopup?: (query: string) => Promise<void>;
  /** A system notification saying only `title` (it stays in the OS history: never phone content). */
  readonly notify?: (title: string) => Promise<void>;
  /**
   * Which window this is: the app (`main`, the default), a phone's call, the
   * share bar, or the viewer of screen session {@link DesktopHost.screenSession}.
   */
  readonly window?: 'main' | 'call' | 'sharebar' | 'viewer';
  /** The screen session a viewer window shows. */
  readonly screenSession?: number;
  /** The app opens the share bar and each viewer in windows of their own (else the main window shows them). */
  readonly screenWindows?: boolean;
  /** Close this window (the call window, once the call is over). */
  readonly closeWindow?: () => Promise<void>;
}

const HostContext = createContext<DesktopHost>({});

export function HostProvider({
  host,
  children,
}: {
  readonly host: DesktopHost;
  readonly children: ReactNode;
}) {
  return <HostContext value={host}>{children}</HostContext>;
}

/** The desktop host (no capabilities outside a provider). */
export function useHost(): DesktopHost {
  return useContext(HostContext);
}
