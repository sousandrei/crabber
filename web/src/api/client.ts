import { createClient } from "@connectrpc/connect";
import { createConnectTransport } from "@connectrpc/connect-web";
import { AccessService } from "./generated/crabber/v1/access_pb";
import { DiscoveryService } from "./generated/crabber/v1/discovery_pb";
import { DownloadService } from "./generated/crabber/v1/download_pb";
import { SelectionService } from "./generated/crabber/v1/selection_pb";
import { SetupService } from "./generated/crabber/v1/setup_pb";
import { SystemService } from "./generated/crabber/v1/system_pb";

const transport = createConnectTransport({ baseUrl: location.origin });
export const setup = createClient(SetupService, transport);
export const access = createClient(AccessService, transport);

export function authenticated(token: string, onExpired: () => void) {
  const session = createConnectTransport({
    baseUrl: location.origin,
    fetch: async (input, init) => {
      const response = await fetch(input, { ...init, redirect: "error" });
      if (response.status === 401) onExpired();
      return response;
    },
    interceptors: [
      (next) => (req) => {
        req.header.set("Authorization", `Bearer ${token}`);
        return next(req);
      },
    ],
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
