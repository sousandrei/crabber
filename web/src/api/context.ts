import { createContext, useContext } from "react";
import type { authenticated } from "./client";

type Session = {
  api: ReturnType<typeof authenticated>;
  username: string;
  downloadsConfigured: boolean;
  administrator: boolean;
  signOut: () => void;
};
export const SessionContext = createContext<Session | null>(null);
export function useSession() {
  const session = useContext(SessionContext);
  if (!session) throw new Error("Missing session");
  return session;
}
