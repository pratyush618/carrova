import { useTranslation } from 'react-i18next';
import type { FeatureState } from '../../bindings/FeatureState';
import type { ScreenSettings } from '../../bindings/ScreenSettings';
import type { WhoCanAsk } from '../../bindings/WhoCanAsk';
import { Badge, Banner, Row, Segmented } from '../../ui';
import { Group } from './Group';
import { ROW_TITLE } from './sections';

/** Each answer and its label (`no_one` can't be a key: i18next reads `_one` as a plural). */
const WHO = [
  ['linked', 'screen.settings.whoOptions.linked'],
  ['no_one', 'screen.settings.whoOptions.nobody'],
] as const;
const NEW_LINKS: readonly FeatureState[] = ['ask', 'on', 'off'];

/** Settings › Screen sharing: its state and the user's choices. */
export interface ScreenSettingsProps {
  /** `null` until loaded. */
  readonly settings: ScreenSettings | null;
  /** The last change could not be saved. */
  readonly failed: boolean;
  readonly onChange: (patch: Partial<ScreenSettings>) => void;
}

/**
 * Who may ask to see this screen and how new links start, then the two
 * rules that are stated, not switched (the bar, pausing while locked),
 * worded for a phone with `phone`.
 */
export function ScreenGroup({
  screen,
  phone = false,
}: {
  readonly screen?: ScreenSettingsProps | undefined;
  readonly phone?: boolean;
}) {
  const { t } = useTranslation();
  if (screen === undefined) return null;
  const { settings, onChange } = screen;
  return (
    <>
      {screen.failed && <Banner tone="warning" title={t('screen.settings.failed')} />}
      <Group title={t('screen.settings.group')}>
        {settings !== null && (
          <>
            <Row
              title={t(ROW_TITLE.screenWho)}
              trail={
                <Segmented<WhoCanAsk>
                  label={t(ROW_TITLE.screenWho)}
                  options={WHO.map(([value, label]) => ({ value, label: t(label) }))}
                  value={settings.who_can_ask}
                  onChange={(who_can_ask) => {
                    onChange({ who_can_ask });
                  }}
                />
              }
            />
            <Row
              title={t(ROW_TITLE.screenNewLinks)}
              sub={t('screen.settings.newLinksSub')}
              trail={
                <Segmented<FeatureState>
                  label={t(ROW_TITLE.screenNewLinks)}
                  options={NEW_LINKS.map((value) => ({
                    value,
                    label: t(`screen.states.${value}`),
                  }))}
                  value={settings.new_links}
                  onChange={(new_links) => {
                    onChange({ new_links });
                  }}
                />
              }
            />
          </>
        )}
        <Row
          title={t(phone ? 'mobile.screen.bar' : ROW_TITLE.screenBar)}
          sub={t(phone ? 'mobile.screen.barSub' : 'screen.settings.barSub')}
          trail={<Badge>{t('screen.settings.barState')}</Badge>}
        />
        <Row
          title={t(ROW_TITLE.screenLock)}
          sub={t(phone ? 'mobile.screen.lockSub' : 'screen.settings.lockSub')}
          trail={<Badge>{t('screen.settings.lockState')}</Badge>}
        />
      </Group>
    </>
  );
}
