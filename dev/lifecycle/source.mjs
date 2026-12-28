import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const name = "Crabber.Fixture.2024.1080p.WEB-DL.mkv";

function torrent(video) {
  const size = 256 * 1024;
  const pieces = [];
  for (let offset = 0; offset < video.length; offset += size) {
    pieces.push(
      createHash("sha1")
        .update(video.subarray(offset, offset + size))
        .digest(),
    );
  }

  // Single private torrent with no trackers. The test introduces one local peer.
  return Buffer.concat([
    Buffer.from(
      `d4:infod6:lengthi${video.length}e4:name${name.length}:${name}12:piece lengthi${size}e6:pieces${pieces.length * 20}:`,
    ),
    ...pieces,
    Buffer.from("7:privatei1eee"),
  ]);
}

const video = readFileSync(`/seed/${name}`);
const file = torrent(video);
const caps = `<caps><searching>
  <search available="yes" supportedParams="q"/>
  <movie-search available="yes" supportedParams="q"/>
  </searching></caps>`;
const results = `<rss xmlns:torznab="http://torznab.com/schemas/2015/feed"><channel><item>
  <title>${name}</title><category>2000</category>
  <enclosure url="http://fixture:8080/sample.torrent" length="${video.length}" type="application/x-bittorrent"/>
  <torznab:attr name="seeders" value="10"/>
  </item></channel></rss>`;

Bun.serve({
  port: 8080,
  fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/sample.torrent")
      return new Response(file, { headers: { "Content-Type": "application/x-bittorrent" } });
    if (url.pathname !== "/api") return new Response(null, { status: 404 });
    return new Response(url.searchParams.get("t") === "caps" ? caps : results, {
      headers: { "Content-Type": "application/xml" },
    });
  },
});
