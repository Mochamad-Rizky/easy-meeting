import { useCallback, useEffect, useState } from "react";
import { getStatus, onStatus, type AppStatus } from "./api";

/** Keep the newer of two snapshots: a command reply can arrive after a newer status event. */
export function newer(current: AppStatus | null, next: AppStatus): AppStatus {
  return current && current.seq > next.seq ? current : next;
}

/** Current app status, kept fresh via the "status" event. */
export function useStatus(): [AppStatus | null, (s: AppStatus) => void] {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const accept = useCallback((s: AppStatus) => setStatus((cur) => newer(cur, s)), []);
  useEffect(() => {
    getStatus().then(accept).catch(console.error);
    const un = onStatus(accept);
    return () => {
      un.then((f) => f());
    };
  }, [accept]);
  return [status, accept];
}
