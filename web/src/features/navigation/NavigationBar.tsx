import { Button } from "@base-ui/react/button";
import { NavigationMenu } from "@base-ui/react/navigation-menu";
import { SearchInput } from "../../components/Input/SearchInput";
import { AccountMenu } from "./AccountMenu";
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
  adult?: boolean;
  onCatalogChange?: () => void;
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
  adult = false,
  onCatalogChange,
  query,
  searchScope,
  onSearch,
  onSettings,
  onSignOut,
}: NavigationBarProps) {
  return (
    <header className={styles.header}>
      <a className={styles.brand} href={links.discover} aria-label="Crabber home">
        <span aria-hidden />
        Crabber
      </a>

      <div className={styles.bar}>
        <div className={styles.search}>
          <SearchInput
            key={adult ? "adult" : "general"}
            label={adult ? "Search adult catalog" : "Search movies and series"}
            placeholder={adult ? "Search 18+" : "Search"}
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

      <div className={styles.account}>
        {onCatalogChange && (
          <Button
            aria-label="Adult catalog"
            title={adult ? "Return to regular catalog" : "Open adult catalog"}
            aria-pressed={adult}
            className={styles.catalog}
            onClick={onCatalogChange}
          >
            18+
          </Button>
        )}
        <AccountMenu username={username} onSettings={onSettings} onSignOut={onSignOut} />
      </div>
    </header>
  );
}
