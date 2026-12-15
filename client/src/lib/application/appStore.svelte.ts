import type { CardViewMode, ObjectType, SpaceSettings } from '$lib/domain/types';
import { i18n } from '$lib/i18n/index.svelte';
import { mapErrorToI18nKey } from '$lib/i18n/errorMap';
import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';

export type ActiveModal =
  | null
  | {
      kind: 'create_object';
      defaultType?: ObjectType;
      projectId?: string | null;
      parentObjectId?: string | null;
      onCreated?: () => void;
    }
  | { kind: 'object_detail'; objectId: string }
  | { kind: 'create_project'; parentProjectId?: string | null; fromSelection?: boolean }
  | { kind: 'icon_picker'; target: 'project' | 'object'; targetId: string; currentIcon: string | null; currentColor: string | null; currentTitle?: string }
  | { kind: 'settings' }
  | { kind: 'biorhythms' }
  | { kind: 'project_schedule'; projectId: string }
  | { kind: 'multi_project'; action: 'archive' | 'trash'; objectIds: string[]; defaultProjectId: string | null };

class AppStore {
  settings = $state<SpaceSettings>({
    spaceId: 'default',
    spaceName: 'InTime Personal',
    spacePath: '',
    locale: 'uk',
    accentColor: '#FF7A00',
    currency: 'UAH',
    profileNickname: 'dionisiu',
    defaultCardViewMode: 'medium',
    dailyEnergyBudget: 12,
    sleepStartMin: 23 * 60,
    sleepEndMin: 7 * 60,
    chronotype: 'normal',
    morningRitualMin: 45,
    eveningRitualMin: 45,
    defaultSleepStartMin: 23 * 60,
    defaultSleepEndMin: 7 * 60,
    sleepHiddenToday: false,
    serverEndpointId: null,
    cacheLimitGb: 50,
    embeddingApiKeys: [],
    embeddingModel: 'gemini-embedding-2-preview',
  });

  showSpaceDrawer = $state(false);
  showRightDrawer = $state(false);
  rightPanelMode = $state<'inbox' | 'buffer'>('inbox');
  showPinnedSheet = $state(false);
  isDesktop = $state(true);
  activeModal = $state<ActiveModal>(null);
  toastText = $state<string | null>(null);
  isBusy = $state(false);
  inTauri = $state(false);

  private toastTimer: ReturnType<typeof setTimeout> | null = null;

  initResponsiveListener(): () => void {
    if (typeof window === 'undefined') return () => {};
    const mq = window.matchMedia('(min-width: 768px)');
    this.isDesktop = mq.matches;
    if (mq.matches) {
      this.showSpaceDrawer = true;
    }
    const handler = (e: MediaQueryListEvent) => {
      this.isDesktop = e.matches;
      if (e.matches) {
        this.showPinnedSheet = false;
      }
    };
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }

  applyAccentColor(color: string): void {
    if (typeof document !== 'undefined') {
      document.documentElement.style.setProperty('--accent', color);
    }
  }

  showToast(message: string): void {
    this.toastText = message;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastText = null;
    }, 3200);
  }

  showError(err: unknown): void {
    const key = mapErrorToI18nKey(err);
    this.showToast(i18n.t(key));
  }

  async loadSettings(): Promise<void> {
    this.inTauri = isTauriRuntime();
    if (!this.inTauri) {
      await i18n.setLocale(navigator.language || 'uk');
      this.applyAccentColor(this.settings.accentColor);
      return;
    }
    try {
      const s = await ipc.getSpaceSettings();
      this.settings = s;
      await i18n.setLocale(s.locale || navigator.language || 'uk');
      this.applyAccentColor(s.accentColor || '#FF7A00');
    } catch (err) {
      await i18n.setLocale('uk');
      this.showError(err);
    }
  }

  async saveSettings(partial: Partial<SpaceSettings>): Promise<void> {
    const next: SpaceSettings = { ...this.settings, ...partial };
    this.settings = next;
    if (partial.locale) {
      await i18n.setLocale(partial.locale);
    }
    if (partial.accentColor) {
      this.applyAccentColor(partial.accentColor);
    }
    if (this.inTauri) {
      try {
        this.settings = await ipc.updateSpaceSettings(next);
      } catch (err) {
        this.showError(err);
      }
    }
  }

  async setDefaultCardViewMode(mode: CardViewMode): Promise<void> {
    await this.saveSettings({ defaultCardViewMode: mode });
  }
}

export const appStore = new AppStore();
