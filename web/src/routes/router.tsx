import { createRootRoute, createRoute, createRouter, Link } from "@tanstack/react-router";
import { SearchX } from "lucide-react";
import { ContentState } from "../components/ContentState/ContentState";
import { Activity } from "../features/activity/Activity";
import { Administration } from "../features/admin/Administration";
import { Details } from "../features/media/Catalog";
import { Discover } from "../features/media/Discover";
import { MyMedia } from "../features/media/MyMedia";
import { Results } from "../features/media/Results";
import { Shell } from "./Shell";

const root = createRootRoute({
  component: Shell,
  notFoundComponent: () => (
    <ContentState
      icon={SearchX}
      title="Page not found"
      description="This address doesn’t match a page in Crabber."
      action={<Link to="/">Go to Discover</Link>}
    />
  ),
});
const home = createRoute({ getParentRoute: () => root, path: "/", component: Discover });
const collection = createRoute({
  getParentRoute: () => root,
  path: "collection/$feed",
  component: function Collection() {
    return <Discover collection={collection.useParams().feed} />;
  },
});
const media = createRoute({ getParentRoute: () => root, path: "media", component: MyMedia });
const activity = createRoute({ getParentRoute: () => root, path: "activity", component: Activity });
const settings = createRoute({
  getParentRoute: () => root,
  path: "settings",
  validateSearch: (input): { tab?: "connections" } =>
    input.tab === "connections" ? { tab: "connections" } : {},
  component: Administration,
});
const search = createRoute({
  getParentRoute: () => root,
  path: "search",
  validateSearch: (input) => ({ q: typeof input.q === "string" ? input.q.trim() : "" }),
  component: function SearchPage() {
    const { q } = search.useSearch();
    return q ? <Results query={q} /> : <Discover />;
  },
});
const title = createRoute({
  getParentRoute: () => root,
  path: "title/$id",
  component: function Title() {
    return <Details id={title.useParams().id} />;
  },
});

export const router = createRouter({
  routeTree: root.addChildren([home, collection, media, activity, search, title, settings]),
  scrollRestoration: true,
});
declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
