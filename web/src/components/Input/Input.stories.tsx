import type { Meta, StoryObj } from "@storybook/react";
import { Link2, UserRound } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Input.stories.module.css";
import { SearchInput } from "./SearchInput";
import { TextInput } from "./TextInput";

export default { title: "Controls/Inputs" } satisfies Meta;

const titles = ["Dune", "Dune: Part Two", "The Bear", "The Last of Us", "Severance", "The Studio"];

function Examples() {
  const [term, setTerm] = useState("");
  const matches = titles.filter((title) => title.toLowerCase().includes(term.toLowerCase()));
  return (
    <Board title="Text input & search">
      <Row title="Account">
        <div className={styles.example}>
          <TextInput label="Jellyfin username" icon={UserRound} autoComplete="off" />
        </div>
      </Row>
      <Row title="Prefilled">
        <div className={styles.example}>
          <TextInput label="Server name" defaultValue="Living room" />
        </div>
      </Row>
      <Row title="Search">
        <div className={styles.example}>
          <SearchInput
            label="Search movies and series"
            placeholder="Search movies and series"
            onSearch={setTerm}
            shortcut
          />
          <div className={styles.results} role="status">
            {term && (matches.join(" · ") || "No matching titles")}
          </div>
        </div>
      </Row>
      <p>
        Try “Dune” or “The Bear” in the sample catalog. Press / to focus search, Enter to search
        immediately or Escape to clear.
      </p>
    </Board>
  );
}
export const Overview: StoryObj = { render: () => <Examples /> };

function Validation() {
  const [url, setUrl] = useState("jellyfin.local");

  const valid = URL.canParse(url) && ["http:", "https:"].includes(new URL(url).protocol);
  return (
    <Board title="Server settings">
      <Row title="Connection">
        <div className={styles.example}>
          <TextInput
            label="Jellyfin URL"
            type="url"
            icon={Link2}
            value={url}
            onValueChange={setUrl}
            hint="Use the address Crabber can reach."
            error={!valid ? "Enter a full URL starting with http:// or https://." : undefined}
          />
        </div>
      </Row>
      <Row title="Disabled">
        <div className={styles.example}>
          <TextInput disabled label="Username" defaultValue="viewer" icon={UserRound} />
        </div>
      </Row>
    </Board>
  );
}

export const States: StoryObj = { render: () => <Validation /> };
