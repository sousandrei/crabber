import type { Meta, StoryObj } from "@storybook/react";
import { Link2, UserRound } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Input.stories.module.css";
import { SearchInput } from "./SearchInput";
import { TextInput } from "./TextInput";

export default { title: "Controls/Inputs" } satisfies Meta;

const titles = ["Dune", "Dune: Part Two", "The Bear", "The Last of Us", "Severance", "The Studio"];

function Sample({ name, shortcut = false }: { name: string; shortcut?: boolean }) {
  const [term, setTerm] = useState("");
  const matches = titles.filter((title) => title.toLowerCase().includes(term.toLowerCase()));
  return (
    <div className={styles.sample}>
      <TextInput
        label="Username"
        icon={UserRound}
        placeholder="Jellyfin username"
        autoComplete="off"
      />
      <div className={styles.search}>
        <SearchInput
          label={`Search ${name}`}
          placeholder="Search movies and series"
          onSearch={setTerm}
          shortcut={shortcut}
        />
        <span role="status">{term && (matches.join(" · ") || "No matching titles")}</span>
      </div>
    </div>
  );
}

export const Compare: StoryObj = {
  render: () => (
    <Board title="Text input & search">
      {["A · Soft", "B · Pill", "C · Inset"].map((name, index) => (
        <Row key={name} title={name}>
          <div className={styles.choice} data-option={index}>
            <Sample name={name} shortcut={index === 0} />
          </div>
        </Row>
      ))}
      <p>
        Try “Dune” or “The Bear” in the sample catalog. Press / to focus the first search, Enter to
        search immediately or Escape to clear.
      </p>
    </Board>
  ),
};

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
export const Labels: StoryObj = {
  render: () => (
    <Board title="Field labels">
      {["A · Floating", "B · Inline", "C · Placeholder"].map((name, index) => (
        <Row title={name} key={name}>
          <div className={styles.labels} data-style={index}>
            {["", "alex"].map((value) => (
              <TextInput
                key={value}
                label="Jellyfin username"
                icon={UserRound}
                placeholder={index === 2 ? "Jellyfin username" : " "}
                defaultValue={value}
                autoComplete="off"
              />
            ))}
          </div>
        </Row>
      ))}
      <p>Each pair shows an empty field and a filled one. Try typing, then move focus away.</p>
    </Board>
  ),
};
