import { expect, it } from "@rstest/core";
import { plan, startStep } from "./plan";

it("keeps a preconfigured Usenet folder but requires a shared path when adding torrents", () => {
  const settings = { sourceKinds: { news: "nzbgeek" } };
  const setup = { torrents: false, usenet: true };
  expect(startStep(settings, setup)).toBe(5);
  expect(plan(settings, setup, { qbittorrent: {} })).toMatchObject({
    storage: false,
    clients: false,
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
