import { Avatar } from "@base-ui/react/avatar";
import { Button } from "@base-ui/react/button";
import { NavigationMenu } from "@base-ui/react/navigation-menu";
import { LogOut, Settings } from "lucide-react";
import { DropdownMenu } from "../../components/DropdownMenu/DropdownMenu";
import { SearchInput } from "../../components/Input/SearchInput";
import styles from "./NavigationBar.module.css";

const destinations = [
  { id: "discover", label: "Discover" },
  { id: "media", label: "My Media" },
  { id: "activity", label: "Activity" },
] as const;

export type Destination = (typeof destinations)[number]["id"];
type NavigationBarProps = {
  current: Destination | null;
  links: Record<Destination, string>;
  activeDownloads: number;
  username: string;
  query?: string;
  searchScope?: string;
  onSearch: (query: string) => void;
  onSettings?: () => void;
  onSignOut: () => void;
};

export function NavigationBar({
  current,
  links,
  activeDownloads,
  username,
  query,
  searchScope,
  onSearch,
  onSettings,
  onSignOut,
}: NavigationBarProps) {
  const actions = [
    ...(onSettings ? [{ label: "Administration", icon: Settings, onSelect: onSettings }] : []),
    { label: "Sign out", icon: LogOut, onSelect: onSignOut },
  ];

  return (
    <header className={styles.header}>
      <a className={styles.brand} href={links.discover} aria-label="Crabber home">
        <span aria-hidden />
        Crabber
      </a>

      <div className={styles.bar}>
        <div className={styles.search}>
          <SearchInput
            label="Search movies and series"
            placeholder="Search"
            shortcut
            initialQuery={query}
            scope={searchScope}
            onSearch={onSearch}
          />
          <Button className={styles.done} onClick={(event) => event.currentTarget.blur()}>
            Done
          </Button>
        </div>
        <NavigationMenu.Root aria-label="Main" className={styles.navigation}>
          <NavigationMenu.List className={styles.links}>
            {destinations.map(({ id, label }) => {
              const activity = id === "activity";
              const count = activity && activeDownloads > 0;
              return (
                <NavigationMenu.Item key={id}>
                  <NavigationMenu.Link
                    href={links[id]}
                    active={current === id}
                    className={styles.link}
                  >
                    <span>{label}</span>
                    {count && (
                      <>
                        <span className={styles.count} aria-hidden>
                          {activeDownloads > 99 ? "99+" : activeDownloads}
                        </span>
                        <span className={styles.srOnly}>
                          , {activeDownloads} active{" "}
                          {activeDownloads === 1 ? "download" : "downloads"}
                        </span>
                      </>
                    )}
                  </NavigationMenu.Link>
                </NavigationMenu.Item>
              );
            })}
          </NavigationMenu.List>
        </NavigationMenu.Root>
      </div>

      <DropdownMenu
        label={`Profile for ${username}`}
        actions={actions}
        trigger={
          <Button className={styles.avatar}>
            <Avatar.Root aria-hidden>
              <Avatar.Fallback>{Array.from(username)[0]?.toUpperCase()}</Avatar.Fallback>
            </Avatar.Root>
          </Button>
        }
      />
    </header>
  );
}
