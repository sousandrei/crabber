import { useEffect, useState } from "react";
import { useSession } from "../../api/context";

import type { ActivityUnit } from "../../api/generated/crabber/v1/selection_pb";
import { windowMs } from "./recent";

function readDismissals(key: string): Record<string, number> {
  try {
    const data = JSON.parse(localStorage.getItem(key) ?? "{}");
    return Object.fromEntries(
      Object.entries(data).filter(
        (entry): entry is [string, number] => typeof entry[1] === "number" && entry[1] > Date.now(),
      ),
    );
  } catch {
    return {};
  }
}

export function useRecent(units: ActivityUnit[]) {
  const { username } = useSession();
  const key = `crabber:recent:${username}`;
  const [dismissed, setDismissed] = useState(() => readDismissals(key));
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    try {
      if (Object.keys(dismissed).length) localStorage.setItem(key, JSON.stringify(dismissed));
      else localStorage.removeItem(key);
    } catch {
      // Private browsing may limit dismissal to this visit.
    }
  }, [key, dismissed]);

  const next = units.reduce((earliest, unit) => {
    const expiry = Number(unit.completedAt ?? 0n) * 1000 + windowMs;
    return expiry > now ? Math.min(earliest, expiry) : earliest;
  }, Infinity);
  useEffect(() => {
    if (!Number.isFinite(next)) return;
    const tick = () => setNow(Date.now());
    const timer = setTimeout(tick, Math.max(0, next - Date.now()));
    document.addEventListener("visibilitychange", tick);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", tick);
    };
  }, [next]);

  function dismiss(items: { key: string; expires: number }[]) {
    setDismissed((previous) => ({
      ...previous,
      ...Object.fromEntries(items.map((item) => [item.key, item.expires])),
    }));
  }
  return { dismiss, dismissed, now };
}
