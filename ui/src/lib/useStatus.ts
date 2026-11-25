import { useEffect, useState } from "react";
import { getStatus, onStatus, type AppStatus } from "./api";

/** Current app status, kept fresh via the "status" event. */
export function useStatus(): [AppStatus | null, (s: AppStatus) => void] {
  const [status, setStatus] = useState<AppStatus | null>(null);
  useEffect(() => {
    getStatus().then(setStatus).catch(console.error);
    const un = onStatus(setStatus);
    return () => {
      un.then((f) => f());
    };
  }, []);
  return [status, setStatus];
}
