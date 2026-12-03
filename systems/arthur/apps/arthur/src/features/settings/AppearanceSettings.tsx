import { useState } from "react";
import { applyTheme, readThemeChoice, saveThemeChoice, THEME_CHOICES, type ThemeChoice } from "../../app/theme";
import { getLanguage, LANGUAGES, setLanguage, useT } from "../../i18n";

/** Dark / Light / System, and the interface language. Per-device preferences, applied immediately. */
export function AppearanceSettings() {
  const t = useT();
  const [choice, setChoice] = useState<ThemeChoice>(readThemeChoice);
  const language = getLanguage();
  function pick(next: ThemeChoice) {
    setChoice(next);
    saveThemeChoice(next);
    applyTheme(next);
  }
  return (
    <>
      <div className="seg flat" role="group" aria-label={t("Theme")}>
        {THEME_CHOICES.map((option) => (
          <button key={option.value} type="button" aria-pressed={choice === option.value} onClick={() => pick(option.value)}>
            {t(option.label)}
          </button>
        ))}
      </div>
      <div className="seg flat" role="group" aria-label={t("Language")} style={{ marginTop: 12 }}>
        {LANGUAGES.map((option) => (
          <button key={option.value} type="button" lang={option.value} aria-pressed={language === option.value} onClick={() => setLanguage(option.value)}>
            {option.label}
          </button>
        ))}
      </div>
    </>
  );
}
