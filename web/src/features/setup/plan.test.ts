import { expect, it } from "@rstest/core";
import { plan, reviewDraft, startStep } from "./plan";

it("keeps a preconfigured Usenet folder but requires a shared path when adding torrents", () => {
  const settings = { sourceKinds: { news: "nzbgeek" } };
  const setup = { torrents: false, usenet: true };
  expect(startStep(settings, setup)).toBe(5);
  expect(plan(settings, setup, { qbittorrent: {} })).toMatchObject({
    storage: false,
    clients: true,
    missing: ["torrent"],
  });
  expect(startStep(settings, { ...setup, torrents: true })).toBe(2);
});

it("checks effective protocols after editing or removing existing sources", () => {
  const settings = { media: "/media", sourceKinds: { first: "torznab", second: "newznab" } };
  const setup = { torrents: true, usenet: true };
  const result = plan(settings, setup, {
    removeSources: ["second"],
    sources: [{ id: "first", kind: "nzbgeek" }],
  });
  expect(result.ids).toEqual(["first"]);
  expect(result.missing).toEqual(["torrent"]);
});

it("offers clients even with preconfigured storage and skips abandoned source edits", () => {
  const settings = { media: "/media", sourceKinds: {} };
  const setup = { torrents: false, usenet: false };
  expect(startStep(settings, setup)).toBe(3);
  const draft = { media: "/media", sources: [{ id: "geek", kind: "nzbgeek" }] };
  const { clients, missing } = plan(settings, setup, draft);
  expect(clients).toBe(false);
  expect(missing).toEqual([]);
  expect(reviewDraft(draft, clients)).toEqual({ media: "/media" });
  expect(reviewDraft(draft, true)).toEqual(draft);
});
