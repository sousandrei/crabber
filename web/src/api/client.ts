import { Code, ConnectError, createClient } from "@connectrpc/connect";
import { createConnectTransport } from "@connectrpc/connect-web";
import { AccessService } from "./generated/crabber/v1/access_pb";
import { DiscoveryService } from "./generated/crabber/v1/discovery_pb";
import { DownloadService } from "./generated/crabber/v1/download_pb";
import { SelectionService } from "./generated/crabber/v1/selection_pb";
import { SetupService } from "./generated/crabber/v1/setup_pb";
import { SystemService } from "./generated/crabber/v1/system_pb";

const options = {
  baseUrl: location.origin,
  interceptors: [
    (next) => (req) => {
      req.header.set("X-Crabber-Session", location.protocol === "https:" ? "secure" : "cookie");
      return next(req);
    },
  ],
} satisfies Parameters<typeof createConnectTransport>[0];
const transport = createConnectTransport({
  ...options,
  fetch: async (input, init) => {
    const response = await fetch(input, { ...init, redirect: "error" });
    // The session middleware may reject a request before Connect encodes a body.
    if (response.status === 401) throw new ConnectError("Sign in required", Code.Unauthenticated);
    return response;
  },
});
export const setup = createClient(SetupService, transport);
export const access = createClient(AccessService, transport);

export function authenticated(onExpired: () => void) {
  const session = createConnectTransport({
    ...options,
    fetch: async (input, init) => {
      const response = await fetch(input, { ...init, redirect: "error" });
      if (response.status === 401) onExpired();
      return response;
    },
  });
  return {
    setup: createClient(SetupService, session),
    system: createClient(SystemService, session),
    access: createClient(AccessService, session),
    discovery: createClient(DiscoveryService, session),
    selections: createClient(SelectionService, session),
    downloads: createClient(DownloadService, session),
  };
}
