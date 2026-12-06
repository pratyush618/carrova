import { useTranslation } from 'react-i18next';
import type { EndedView } from '../../bindings/EndedView';
import { Toast } from '../../ui';

/** How a screen session ended: who, how long and why. Nothing of it is kept. */
export function EndedNote({
  ended,
  onDismiss,
}: {
  readonly ended: EndedView;
  readonly onDismiss: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Toast icon="eye" onDismiss={onDismiss}>
      <b>{t(`screen.ended.title.${ended.title_key}`, { name: ended.peer_name })}</b>{' '}
      {t('screen.ended.minutes', { count: ended.minutes })} {t(`screen.ended.why.${ended.why_key}`)}
    </Toast>
  );
}
