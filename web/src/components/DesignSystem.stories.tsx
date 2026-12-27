import type { Meta, StoryObj } from "@storybook/react";
import { Check, Download, Info, Pin, UserRound } from "lucide-react";
import { type ReactNode, useState } from "react";
import { movies } from "../../.storybook/artwork/feeds";
import { titles } from "../../.storybook/artwork/titles";
import { Board } from "../../.storybook/Board";
import { DownloadExample } from "../features/activity/DownloadItem.example";
import { MediaCard } from "../features/media/MediaCard";
import { MediaCarousel } from "../features/media/MediaCarousel";
import { SeasonExample } from "../features/media/seasons/SeasonList.example";
import { TitleExample } from "../features/media/TitleDetails.example";
import { NavigationExample } from "../features/navigation/NavigationExample";
import { Artwork } from "./Artwork/Artwork";
import { Badge } from "./Badge/Badge";
import { Button } from "./Button/Button";
import { Checkbox } from "./Choice/Checkbox";
import { RadioGroup } from "./Choice/RadioGroup";
import { Switch } from "./Choice/Switch";
import { RetryExample } from "./ContentState/ContentState.example";
import styles from "./DesignSystem.stories.module.css";
import { DropdownMenu } from "./DropdownMenu/DropdownMenu";
import { Accordion } from "./Expansion/Accordion";
import { Disclosure } from "./Expansion/Disclosure";
import { IconButton } from "./IconButton/IconButton";
import { PasswordInput } from "./Input/PasswordInput";
import { SearchInput } from "./Input/SearchInput";
import { TextInput } from "./Input/TextInput";
import { AlertDialog } from "./Overlay/AlertDialog";
import { DownloadOptions } from "./Overlay/DownloadOptions.example";
import { Popover } from "./Popover/Popover";
import { Progress } from "./Progress/Progress";
import { SegmentedControl } from "./SegmentedControl/SegmentedControl";
import { Select } from "./Select/Select";
import { Skeleton } from "./Skeleton/Skeleton";
import { Tabs } from "./Tabs/Tabs";
import { ToastProvider, useToast } from "./Toast/Toast";
import { Tooltip } from "./Tooltip/Tooltip";

export default { title: "Design System/Overview" } satisfies Meta;

function Sample({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className={styles.sample}>
      <h2>{name}</h2>
      <div>{children}</div>
    </section>
  );
}
const choices = (labels: string[]) => labels.map((label) => ({ label, value: label }));

function Inputs() {
  const [term, search] = useState("");
  const [quality, setQuality] = useState("1080p");
  const [type, setType] = useState("All");
  const [policy, setPolicy] = useState("Balanced");
  const [season, setSeason] = useState(true);
  const [keep, setKeep] = useState(false);
  return (
    <>
      <Sample name="Text Input">
        <TextInput icon={UserRound} label="Jellyfin username" />
      </Sample>
      <Sample name="Password Input">
        <PasswordInput label="Jellyfin password" />
      </Sample>
      <Sample name="Search Input">
        <SearchInput label="Search" placeholder="Search titles" onSearch={search} />
        {term && (
          <small role="status">
            {["Dune", "Arrival", "The Bear"]
              .filter((title) => title.toLowerCase().includes(term.toLowerCase()))
              .join(", ") || "No matches"}
          </small>
        )}
      </Sample>
      <Sample name="Select">
        <Select
          label="Quality"
          value={quality}
          options={choices(["720p", "1080p", "4K", "Max"])}
          onValueChange={setQuality}
        />
      </Sample>
      <Sample name="Segmented Control">
        <SegmentedControl
          label="Media type"
          value={type}
          onValueChange={setType}
          options={choices(["All", "Movies", "Series"])}
        />
      </Sample>
      <Sample name="Checkbox">
        <Checkbox label="Season 1" checked={season} onCheckedChange={setSeason} />
      </Sample>
      <Sample name="Switch">
        <Switch label="Keep forever" checked={keep} onCheckedChange={setKeep} />
      </Sample>
      <Sample name="Radio Group">
        <RadioGroup
          label="Cleanup"
          options={choices(["Keep everything", "Balanced", "Save space"])}
          value={policy}
          onValueChange={setPolicy}
        />
      </Sample>
    </>
  );
}

function Gallery() {
  const notify = useToast();
  const preview = (title: string) => notify({ tone: "info", title });
  const [pinned, setPinned] = useState(false);
  return (
    <Board title="Design system">
      <div className={styles.grid}>
        <Sample name="Button">
          <Button onClick={() => preview("Download preview")}>
            <Download aria-hidden />
            Download
          </Button>
        </Sample>
        <Sample name="Icon Button">
          <IconButton
            label="Pin title"
            icon={pinned ? Check : Pin}
            aria-pressed={pinned}
            onClick={() => setPinned(!pinned)}
          />
        </Sample>
        <Sample name="Dropdown Menu">
          <DropdownMenu
            label="Title actions"
            actions={[
              { label: "View details", icon: Info, onSelect: () => preview("Dune · 2021") },
              { label: "Download", icon: Download, onSelect: () => preview("Download preview") },
            ]}
          />
        </Sample>
        <Inputs />
        <Sample name="Tabs">
          <Tabs
            label="Library"
            items={[
              { value: "movies", label: "Movies", content: "Dune · Arrival" },
              { value: "series", label: "Series", content: "The Bear" },
            ]}
          />
        </Sample>
        <Sample name="Accordion">
          <Accordion
            items={[
              { value: "1", label: "Season 1", content: "8 episodes" },
              { value: "2", label: "Season 2", content: "10 episodes" },
            ]}
          />
        </Sample>
        <Sample name="Disclosure">
          <Disclosure label="Download details">1080p · 8.6 GB</Disclosure>
        </Sample>
        <Sample name="Dialog">
          <DownloadOptions report={preview} />
        </Sample>
        <Sample name="Alert Dialog">
          <AlertDialog
            title="Delete Dune?"
            description="This removes the movie from the shared library."
            trigger={<Button variant="danger">Delete</Button>}
            confirmLabel="Delete movie"
            onConfirm={() => preview("Preview only. No files removed.")}
          >
            Dune · 2021 · 8.6 GB
          </AlertDialog>
        </Sample>
        <Sample name="Sheet">
          <DownloadOptions sheet report={preview} />
        </Sample>
        <Sample name="Tooltip">
          <Tooltip text="Shows download progress">
            <Button variant="secondary" onClick={() => preview("Dune · 72%")}>
              Activity
            </Button>
          </Tooltip>
        </Sample>
        <Sample name="Popover">
          <Popover title="Downloads" trigger={<Button variant="secondary">Preview</Button>}>
            Dune · 72%
          </Popover>
        </Sample>
        <Sample name="Toast">
          <Button variant="secondary" onClick={() => preview("Waiting for a release")}>
            Show notice
          </Button>
        </Sample>
        <Sample name="Badge">
          <Badge icon={Check} tone="success">
            Ready
          </Badge>
        </Sample>
        <Sample name="Progress">
          <Progress label="Downloading" value={72} />
        </Sample>
        <Sample name="Artwork">
          <div>
            <Artwork alt="Waves breaking against a rock at sea" src={titles[1].src} />
          </div>
        </Sample>
        <Sample name="Media Card">
          <MediaCard {...titles[0]} href={titles[0].src} />
        </Sample>
        <Sample name="Skeleton">
          <Skeleton height={46} borderRadius={14} />
        </Sample>
      </div>
      <MediaCarousel title="Media Carousel" items={movies} />
      <TitleExample embedded />
      <section>
        <h2>Season List</h2>
        <SeasonExample />
      </section>
      <section>
        <h2>Download Item</h2>
        <DownloadExample single />
      </section>
      <section>
        <h2>Content State</h2>
        <RetryExample />
      </section>
      <section>
        <h2>Navigation Bar</h2>
        <NavigationExample embedded />
      </section>
    </Board>
  );
}

export const Overview: StoryObj = {
  render: () => (
    <ToastProvider>
      <Gallery />
    </ToastProvider>
  ),
};
