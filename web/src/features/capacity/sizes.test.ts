import { create } from "@bufbuild/protobuf";
import { expect, it } from "@rstest/core";
import { DownloadSchema } from "../../api/generated/crabber/v1/download_pb";
import { MediaFileSchema } from "../../api/generated/crabber/v1/system_pb";
import { footprint } from "./sizes";

const pack = create(DownloadSchema, {
  id: "pack",
  mediaIds: ["a", "b"],
  progress: { sizeBytes: 500n },
});
const jobs = new Map(pack.mediaIds.map((id) => [id, pack]));

it("counts a pack once and does not charge it to an individual episode", () => {
  expect(footprint(["a", "b", "a"], new Map(), jobs)).toEqual({
    size: 500n,
    estimated: true,
    partial: false,
  });
  expect(footprint(["a"], new Map(), jobs)).toBeUndefined();
});

it("uses the current verified files without adding overlapping estimates or retired files", () => {
  const file = create(MediaFileSchema, { mediaId: "a", downloadId: "pack", bytes: 100n });
  const old = create(MediaFileSchema, { mediaId: "b", downloadId: "retired", bytes: 300n });
  const verified = new Map([
    ["a", file],
    ["b", old],
  ]);
  expect(footprint(["a", "b"], verified, jobs)).toEqual({
    size: 100n,
    estimated: false,
    partial: true,
  });
  verified.set("b", { ...old, downloadId: "pack" });
  expect(footprint(["a", "b"], verified, jobs)).toEqual({
    size: 400n,
    estimated: false,
    partial: false,
  });
});
