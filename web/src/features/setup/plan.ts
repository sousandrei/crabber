import type {
  GetSettingsResponse,
  GetSetupResponse,
} from "../../api/generated/crabber/v1/setup_pb";
import { protocol } from "../admin/protocol";
import type { Draft } from "../admin/SaveSettings";

type Deployment = Pick<GetSettingsResponse, "media" | "sourceKinds">;
type Clients = Pick<GetSetupResponse, "torrents" | "usenet">;

export function plan(settings: Deployment, setup: Clients, draft: Draft) {
  const torrent = setup.torrents || !!draft.qbittorrent;
  const usenet = setup.usenet || !!draft.sabnzbd;
  const root = (draft.media ?? settings.media)?.trim();
  const storage = !!root || (setup.usenet && !torrent && !draft.jellyfinMedia);
  const clients = torrent || usenet;

  const sources = new Map(Object.entries(settings.sourceKinds));
  for (const id of draft.removeSources ?? []) sources.delete(id);
  for (const source of draft.sources ?? [])
    if (source.id && source.kind) sources.set(source.id, source.kind);
  const kinds = new Set([...sources.values()].map(protocol));
  const missing = [
    torrent && !kinds.has("torrent") && "torrent",
    usenet && !kinds.has("usenet") && "Usenet",
  ].filter(Boolean);
  const solverRequired = draft.sources?.some((s) => s.flaresolverr);
  return { torrent, usenet, storage, clients, missing, solverRequired, ids: [...sources.keys()] };
}

export function startStep(settings: Deployment, setup: Clients) {
  const { storage, clients, missing } = plan(settings, setup, {});
  if (!storage) return 2;
  if (!clients) return 3;
  return missing.length ? 4 : 5;
}

export function reviewDraft(draft: Draft, clients: boolean): Draft {
  if (clients) return draft;

  // Going back and removing the last client also skips its source edits.
  const next = { ...draft };
  delete next.sources;
  delete next.removeSources;
  delete next.flaresolverrUrl;
  return next;
}
