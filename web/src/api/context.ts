import { createContext, useContext } from "react";
import type { authenticated } from "./client";
import type { GetSetupResponse } from "./generated/crabber/v1/setup_pb";

type Session = {
  api: ReturnType<typeof authenticated>;
  username: string;
  downloadsConfigured: boolean;
  adultEnabled: boolean;
  adult: boolean;
  updateSetup: (setup: GetSetupResponse) => void;
  administrator: boolean;
  signOut: () => void;
};
export const SessionContext = createContext<Session | null>(null);
export function useSession() {
  const session = useContext(SessionContext);
  if (!session) throw new Error("Missing session");
  return session;
}
