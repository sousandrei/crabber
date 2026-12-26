import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Input.stories.module.css";
import { SearchInput } from "./SearchInput";
export default { title: "Components/Inputs/Search Input", component: SearchInput } satisfies Meta<
  typeof SearchInput
>;
const titles = ["Dune", "Dune: Part Two", "The Bear", "The Last of Us", "Severance", "The Studio"];

function Examples() {
  const [term, setTerm] = useState("");
  const matches = titles.filter((title) => title.toLowerCase().includes(term.toLowerCase()));
  return (
    <Board title="Search input">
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
