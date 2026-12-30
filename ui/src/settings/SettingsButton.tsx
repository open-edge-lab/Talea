import { useState } from 'react';
import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import { SettingsDialog } from './SettingsDialog';

/** Apre le impostazioni, che valgono per tutta l'applicazione. */
export function SettingsButton() {
  const { settings } = useMessages();
  const [isOpen, setIsOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        title={settings.title}
        aria-label={settings.title}
        onClick={() => setIsOpen(true)}
        className="tool"
      >
        <Icon name="settings" />
      </button>
      {isOpen === true && <SettingsDialog onClose={() => setIsOpen(false)} />}
    </>
  );
}
