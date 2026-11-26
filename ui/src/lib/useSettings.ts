import { useCallback, useEffect, useState } from "react";
import { getSettings, onSettings, updateSettings, type Settings } from "./api";

/** Persisted settings, kept in sync across windows via the "settings" event. */
export function useSettings(): [Settings | null, (patch: (s: Settings) => Settings) => Promise<void>] {
  const [settings, setSettings] = useState<Settings | null>(null);
  useEffect(() => {
    getSettings().then(setSettings).catch(console.error);
    const un = onSettings(setSettings);
    return () => {
      un.then((f) => f());
    };
  }, []);
  const update = useCallback(
    async (patch: (s: Settings) => Settings) => {
      if (!settings) return;
      setSettings(await updateSettings(patch(settings)));
    },
    [settings],
  );
  return [settings, update];
}
