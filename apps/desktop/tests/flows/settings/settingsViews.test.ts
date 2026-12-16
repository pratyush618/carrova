import { describe, expect, it } from 'vitest';
import { idle } from '@/flows/remote';
import type { FileManagerStatus } from '@/bindings/FileManagerStatus';
import type { Settings } from '@/bindings/Settings';
import {
  offerFileManager,
  pausedUntil,
  recipeCheck,
  settingsModel,
  updateModel,
} from '@/flows/settings/settingsViews';

const SETTINGS: Settings = {
  auto_check_recipes: true,
  auto_check_app: true,
  theme: null,
  reduce_motion: null,
  language: null,
  move_defaults: { conflict_rule: 'replace', retention: 'until_dismissed', include_caches: false },
  start_in_manual: false,
  file_manager_asked: false,
  background: { keep_running: true, start_at_login: false, lean: true },
  alerts: {
    system: true,
    wake_screen: true,
    names_on_lock_screen: false,
    paused_until: null,
    requests: 'popup_and_bell',
    moves: 'popup_and_bell',
    nearby: 'bell_only',
    updates: 'bell_only',
  },
  nearby: { remember: true, accept_known: true, wol_hints: false },
  app_update: { mobile_data: false, last_checked: null, last_run: null },
};

/** Visibility not loaded, nothing remembered. */
const NO_DEVICES = { visibility: null, known: [], failed: null };

const error = { code: 'network', message: 'Offline', hint: null } as const;

describe('settings views', () => {
  it('says closing minimises where the desktop has no tray', () => {
    const about = {
      app_version: '1',
      engine_version: '1',
      device_name: null,
      os: 'linux',
      known_send: false,
    } as const;
    const model = (statusTray: boolean | null, keepRunning = true) =>
      settingsModel(
        {
          settings: {
            ...SETTINGS,
            background: { ...SETTINGS.background, keep_running: keepRunning },
          },
          fileManager: null,
          fileManagerFailed: false,
          consent: 'unset',
          reports: [],
          recipes: null,
          check: idle,
          install: idle,
          devices: NO_DEVICES,
          update: idle,
          about: statusTray === null ? null : { ...about, status_tray: statusTray },
        },
        new Date(),
      ).minimisesOnClose;
    expect(model(false)).toBe(true);
    expect(model(true)).toBe(false);
    expect(model(null)).toBe(false);
    expect(model(false, false)).toBe(false);
  });

  it('says "try again later" when the recipe feed is unreachable', () => {
    expect(recipeCheck({ status: 'ready', value: { kind: 'retry_later' } }, idle)).toEqual({
      status: 'retry_later',
    });
    expect(
      recipeCheck({ status: 'ready', value: { kind: 'up_to_date', version: 3 } }, idle),
    ).toEqual({ status: 'up_to_date' });
  });

  it('says a rolled-back list is not offered again, not that it is up to date', () => {
    expect(recipeCheck({ status: 'ready', value: { kind: 'refused', version: 5 } }, idle)).toEqual({
      status: 'refused',
      version: 5,
    });
  });

  it('offers a newer list, then installs it only when asked', () => {
    const offered = { status: 'ready', value: { kind: 'available', version: 4 } } as const;
    expect(recipeCheck(offered, idle)).toEqual({ status: 'available', version: 4 });
    expect(recipeCheck(offered, { status: 'loading', last: null })).toEqual({
      status: 'installing',
      version: 4,
    });
    expect(
      recipeCheck(offered, { status: 'ready', value: { kind: 'updated', version: 4 } }),
    ).toEqual({ status: 'updated', version: 4 });
    expect(recipeCheck(offered, { status: 'failed', error, last: null })).toEqual({
      status: 'failed',
      error,
    });
  });

  it('pauses alerts for an hour or until the next local midnight', () => {
    const now = new Date(2026, 10, 12, 21, 30);
    const seconds = (d: Date) => d.getTime() / 1000;
    expect(pausedUntil('off', now)).toBeNull();
    expect(pausedUntil('hour', now)).toBe(seconds(now) + 3600);
    expect(pausedUntil('tomorrow', now)).toBe(seconds(new Date(2026, 10, 13)));
  });

  it('treats a pause as over once its time has passed', () => {
    const now = new Date(2026, 10, 12, 21, 30);
    const at = (seconds: number) => ({
      settings: { ...SETTINGS, alerts: { ...SETTINGS.alerts, paused_until: seconds } },
      fileManager: null,
      fileManagerFailed: false,
      consent: 'unset' as const,
      reports: [],
      recipes: null,
      check: idle,
      install: idle,
      devices: NO_DEVICES,
      update: idle,
      about: null,
    });
    const seconds = now.getTime() / 1000;
    expect(settingsModel(at(seconds - 60), now).pausedUntil).toBeNull();
    expect(settingsModel(at(seconds), now).pausedUntil).toBeNull();
    expect(settingsModel(at(seconds + 60), now).pausedUntil).toEqual(
      new Date((seconds + 60) * 1000),
    );
  });

  it('follows the system theme and motion unless the user chose', () => {
    const model = settingsModel(
      {
        settings: { ...SETTINGS, auto_check_app: false, reduce_motion: true, language: 'fr' },
        fileManager: null,
        fileManagerFailed: false,
        consent: 'unset',
        reports: [{ id: '1', when: 0, kind: 'error', headline: 'Boom' }],
        recipes: null,
        check: idle,
        install: idle,
        devices: NO_DEVICES,
        update: {
          status: 'ready',
          value: {
            status: 'available',
            version: '0.3.0',
            current_version: '0.2.0',
            notes: null,
            date: null,
          },
        },
        about: null,
      },
      new Date(),
    );
    expect(model).toMatchObject({
      appearance: 'system',
      motion: 'reduce',
      language: 'fr',
      errorReports: false,
    });
    expect(model.update).toEqual({ version: '0.3.0' });
    expect(model.reports).toHaveLength(1);
    expect(model.fileManager).toBeNull();
  });

  it('settings toggle reflects status: on when written, hidden when unsupported, notes kept', () => {
    const sources = (fileManager: FileManagerStatus | null, fileManagerFailed = false) =>
      settingsModel(
        {
          settings: { ...SETTINGS, start_in_manual: true },
          fileManager,
          fileManagerFailed,
          consent: 'denied',
          reports: [],
          recipes: null,
          check: idle,
          install: idle,
          devices: NO_DEVICES,
          update: idle,
          about: null,
        },
        new Date(),
      );
    const skipped = ['Thunar: uca.xml is not valid; left unchanged'];
    expect(sources({ supported: true, installed: true, skipped })).toMatchObject({
      startInManual: true,
      fileManager: { on: true, skipped, failed: false },
    });
    expect(sources({ supported: true, installed: false, skipped: [] }, true).fileManager).toEqual({
      on: false,
      skipped: [],
      failed: true,
    });
    expect(sources({ supported: false, installed: false, skipped: [] }).fileManager).toBeNull();
  });

  it('home asks once about the file manager: only where supported, not yet written or answered', () => {
    const status = { supported: true, installed: false, skipped: [] };
    expect(offerFileManager(SETTINGS, status)).toBe(true);
    expect(offerFileManager({ ...SETTINGS, file_manager_asked: true }, status)).toBe(false);
    expect(offerFileManager(SETTINGS, { ...status, installed: true })).toBe(false);
    expect(offerFileManager(SETTINGS, { ...status, supported: false })).toBe(false);
    expect(offerFileManager(SETTINGS, null)).toBe(false);
    expect(offerFileManager(null, status)).toBe(false);
  });

  it('walks the update dialog from offer to installed, and shows failures', () => {
    const offer = {
      status: 'ready',
      value: {
        status: 'available',
        version: '0.3.0',
        current_version: '0.2.0',
        notes: 'New',
        date: null,
      },
    } as const;
    const loading = { status: 'loading', last: null } as const;
    expect(updateModel(offer, idle, null, null)).toEqual({
      status: 'available',
      version: '0.3.0',
      notes: 'New',
    });
    expect(updateModel(offer, loading, '0.3.0', null)).toEqual({
      status: 'downloading',
      version: '0.3.0',
      progress: null,
    });
    const done = (status: 'installed' | 'handed') =>
      ({ status: 'ready', value: { status, version: '0.3.0' } }) as const;
    expect(updateModel(offer, done('installed'), '0.3.0', null).status).toBe('installed');
    expect(updateModel({ status: 'failed', error, last: null }, idle, null, null)).toEqual({
      status: 'failed',
      error,
      version: null,
    });
  });

  it('follows the install step by step while it runs', () => {
    const offer = {
      status: 'ready',
      value: {
        status: 'available',
        version: '0.3.0',
        current_version: '0.2.0',
        notes: null,
        date: null,
      },
    } as const;
    const loading = { status: 'loading', last: null } as const;
    const progress = {
      done: 40,
      total: 100,
      percent: 40,
      bytes_per_sec: 10,
      secs_left: 6,
    };
    expect(
      updateModel(offer, loading, '0.3.0', { step: 'downloading', ...progress }),
    ).toMatchObject({ status: 'downloading', progress });
    expect(updateModel(offer, loading, '0.3.0', { step: 'verifying' }).status).toBe('verifying');
    expect(updateModel(offer, loading, '0.3.0', { step: 'waiting', blocker: 'call' })).toEqual({
      status: 'waiting',
      version: '0.3.0',
      blocker: 'call',
    });
    expect(updateModel(offer, loading, '0.3.0', { step: 'installing' }).status).toBe('installing');
  });

  it("follows a phone's download through pause, Wi-Fi and the install permission", () => {
    const offer = {
      status: 'ready',
      value: {
        status: 'available',
        version: '0.3.0',
        current_version: '0.2.0',
        notes: null,
        date: null,
      },
    } as const;
    const loading = { status: 'loading', last: null } as const;
    const still = { done: 40, total: 100, percent: 40, bytes_per_sec: null, secs_left: null };
    expect(updateModel(offer, loading, '0.3.0', { step: 'paused', ...still })).toMatchObject({
      status: 'paused',
      version: '0.3.0',
      progress: still,
    });
    expect(updateModel(offer, loading, '0.3.0', { step: 'waiting', blocker: 'wifi' })).toEqual({
      status: 'waiting',
      version: '0.3.0',
      blocker: 'wifi',
    });
    expect(updateModel(offer, loading, '0.3.0', { step: 'needs_permission' })).toEqual({
      status: 'permission',
      version: '0.3.0',
    });
    // Handed to Android's installer is not installed: Android still asks.
    const handed = { status: 'ready', value: { status: 'handed', version: '0.3.0' } } as const;
    expect(updateModel(offer, handed, '0.3.0', null)).toEqual({
      status: 'handed',
      version: '0.3.0',
    });
  });

  it('offers a failed install again, and goes back to the offer when cancelled', () => {
    const offer = {
      status: 'ready',
      value: {
        status: 'available',
        version: '0.3.0',
        current_version: '0.2.0',
        notes: null,
        date: null,
      },
    } as const;
    const failed = (code: 'network' | 'cancelled') =>
      ({ status: 'failed', error: { ...error, code }, last: null }) as const;
    expect(updateModel(offer, failed('network'), '0.3.0', null)).toMatchObject({
      status: 'failed',
      version: '0.3.0',
    });
    expect(updateModel(offer, failed('cancelled'), '0.3.0', { step: 'verifying' }).status).toBe(
      'available',
    );
  });
});
