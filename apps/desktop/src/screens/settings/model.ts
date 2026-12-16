import type { AlertSettings } from '../../bindings/AlertSettings';
import type { BackgroundSettings } from '../../bindings/BackgroundSettings';
import type { Language } from '../../bindings/Language';
import type { NearbySettings } from '../../bindings/NearbySettings';
import type {
  BridgeError,
  ClipSettings,
  DownloadView,
  MoveDefaults,
  OsKind,
  UpdateBlocker,
  VisibilityChoice,
} from '../../engine/types';
import type { DeviceChange } from '../nearby/model';
import type { SettingsSection } from './sections';

export type Appearance = 'system' | 'light' | 'dark';
export type MotionChoice = 'system' | 'reduce';
export type LanguageChoice = 'system' | Language;

/** How long "Pause all alerts" holds pop-ups back. */
export type PauseChoice = 'off' | 'hour' | 'tomorrow';

/** Where the recipes in use came from. */
export type RecipeSource =
  { readonly kind: 'dev' } | { readonly kind: 'installed' | 'shipped'; readonly version: number };

/** The last "Check now" for recipes, and the install of a list it offered. */
export type RecipeCheck =
  | { readonly status: 'idle' | 'checking' | 'up_to_date' | 'retry_later' }
  | {
      readonly status: 'available' | 'installing' | 'updated' | 'refused';
      readonly version: number;
    }
  | { readonly status: 'failed'; readonly error: BridgeError };

/** One stored error report (redacted by the engine). */
export interface ReportLine {
  readonly id: string;
  readonly when: Date;
  readonly headline: string;
}

/** Settings the bridge persists, plus recipes, updates and error reports. */
export interface SettingsModel {
  readonly now: Date;
  readonly background: BackgroundSettings;
  /** Keep running is on but the desktop has no tray: closing minimises instead. */
  readonly minimisesOnClose: boolean;
  readonly alerts: AlertSettings;
  /** When pop-ups resume; `null` when not paused (a pause that has run out is over). */
  readonly pausedUntil: Date | null;
  readonly appearance: Appearance;
  readonly motion: MotionChoice;
  readonly language: LanguageChoice;
  readonly autoCheckRecipes: boolean;
  readonly autoCheckApp: boolean;
  readonly recipes: {
    readonly source: RecipeSource;
    readonly verified: number;
    readonly community: number;
    /** Recipes from an unsigned developer folder. */
    readonly unverified: number;
    readonly check: RecipeCheck;
  } | null;
  /** Keep local error reports (consent). */
  readonly errorReports: boolean;
  readonly reports: readonly ReportLine[];
  /** A newer Carrova the last check found, if any. */
  readonly update: { readonly version: string } | null;
  /** The running Carrova's version; `null` until the engine answered. */
  readonly appVersion: string | null;
  /** What every new move starts with (each move can still change it). */
  readonly moveDefaults: MoveDefaults;
  /** Send opens in Manual mode. */
  readonly startInManual: boolean;
  /** "Send with Carrova" in the file manager; `null` hides the row (this OS has no entries). */
  readonly fileManager: {
    readonly on: boolean;
    /** File managers left untouched and why (the engine's words). */
    readonly skipped: readonly string[];
    /** The last change could not be made. */
    readonly failed: boolean;
  } | null;
  /** Remembering devices, requests from them, Wake-on-LAN hints. */
  readonly nearby: NearbySettings;
  /** Who can find this computer (the Nearby pill's value); `null` until loaded. */
  readonly visibility: VisibilityChoice | null;
  /** How many devices this computer remembers. */
  readonly knownDevices: number;
  /** The last change to the devices the engine refused. */
  readonly devicesFailed: DeviceChange | null;
  /** Trusted computers send moves without a code (`about().known_send`). */
  readonly knownSend: boolean;
}

/** One remembered device, as Settings → Known devices lists it. */
export interface KnownDeviceLine {
  readonly id: string;
  /** Its local (renamable) name. */
  readonly name: string;
  readonly os: OsKind;
  /** Its key's fingerprint (`7F3A·19C2`). */
  readonly fingerprint: string;
  readonly lastMove: Date | null;
}

export interface KnownDevicesIntents {
  readonly onRename: (id: string, name: string) => void;
  readonly onForget: (id: string) => void;
  readonly onForgetAll: () => void;
  readonly onDone: () => void;
}

export interface SettingsIntents {
  readonly onAppearance: (value: Appearance) => void;
  readonly onMotion: (value: MotionChoice) => void;
  readonly onLanguage: (value: LanguageChoice) => void;
  readonly onAutoCheckRecipes: (on: boolean) => void;
  readonly onAutoCheckApp: (on: boolean) => void;
  readonly onCheckRecipes: () => void;
  /** Installs the newer list the last check offered. */
  readonly onInstallRecipes: () => void;
  readonly onErrorReports: (on: boolean) => void;
  readonly onOpenReport: (id: string) => void;
  readonly onClearReports: () => void;
  readonly onUpdates: () => void;
  readonly onAbout: () => void;
  readonly onMoveDefaults: (patch: Partial<MoveDefaults>) => void;
  readonly onStartInManual: (on: boolean) => void;
  /** Write (`true`) or remove the file-manager entries. */
  readonly onFileManager: (on: boolean) => void;
  readonly onBackground: (patch: Partial<BackgroundSettings>) => void;
  readonly onNearby: (patch: Partial<NearbySettings>) => void;
  readonly onVisibility: (choice: VisibilityChoice) => void;
  /** Open the known devices sheet. */
  readonly onKnownDevices: () => void;
  /** Ask before giving this computer a new identity. */
  readonly onResetIdentity: () => void;
  readonly onAlerts: (patch: Partial<AlertSettings>) => void;
  readonly onPause: (choice: PauseChoice) => void;
  readonly onSection: (section: SettingsSection) => void;
  readonly onOpenDevice: (id: string) => void;
  readonly onAddDevice: () => void;
  readonly onLinkComputer: () => void;
  /** Open the clipboard history sheet. */
  readonly onClipHistory: () => void;
  /** Change the clipboard settings (only the fields given). */
  readonly onClip: (patch: Partial<ClipSettings>) => void;
  /** Leave Settings for the page it was opened from. */
  readonly onBack: () => void;
}

/**
 * The app update dialog: checking, nothing new, an offer, then the install's steps
 * (download, signature check, waiting for a move or call, install) and the restart.
 * A phone's download can also pause, wait for Wi-Fi and wait for the install permission;
 * `handed` means given to Android's installer, which still asks before installing.
 */
export type UpdateModel =
  | { readonly status: 'checking' | 'up_to_date' }
  | { readonly status: 'available'; readonly version: string; readonly notes: string | null }
  | {
      readonly status: 'downloading';
      readonly version: string;
      /** `null` until the first bytes arrive. */
      readonly progress: DownloadView | null;
    }
  /** A phone's download, paused by the user. */
  | { readonly status: 'paused'; readonly version: string; readonly progress: DownloadView }
  | { readonly status: 'waiting'; readonly version: string; readonly blocker: UpdateBlocker }
  /** A phone's checked download, waiting for Android's "Install unknown apps". */
  | {
      readonly status: 'verifying' | 'permission' | 'installing' | 'installed' | 'handed';
      readonly version: string;
    }
  | {
      readonly status: 'failed';
      readonly error: BridgeError;
      /** The version to download again; `null` when the check itself failed. */
      readonly version: string | null;
    };

export interface UpdateIntents {
  readonly onLater: () => void;
  /** Install (again, after a failure) the version on offer. */
  readonly onInstall: () => void;
  /** Stop the install in progress; nothing changes. */
  readonly onCancel: () => void;
  /** Install now although a move or call runs (the dialog asks first). */
  readonly onInstallAnyway: () => void;
  readonly onRestart: () => void;
}

/** One error report, exactly as it would be sent, and the issue text once prepared. */
export interface CrashModel {
  readonly report: readonly string[];
  /** The prefilled GitHub issue, shown in full before it is opened. */
  readonly draft: { readonly title: string; readonly body: string } | null;
}

export interface CrashIntents {
  readonly onDontSend: () => void;
  /** Prepares the issue text, then (second press) opens it in the browser. */
  readonly onSend: () => void;
  readonly onDelete?: () => void;
}

export interface AboutModel {
  /** Unknown until the engine reports it. */
  readonly version: string | null;
  readonly engineVersion: string | null;
  /** This computer's name, when the system tells it. */
  readonly device: string | null;
  readonly os: OsKind | null;
  readonly licence: string;
}

export interface AboutIntents {
  readonly onSource?: () => void;
  readonly onThirdParty?: () => void;
  readonly onClose: () => void;
}
