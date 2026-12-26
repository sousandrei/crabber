import type { Meta, StoryObj } from "@storybook/react";
import { Info, Play, Settings2, Trash2 } from "lucide-react";
import { useState } from "react";
import { Board } from "../../../.storybook/Board";
import { DropdownMenu } from "./DropdownMenu";
import styles from "./DropdownMenu.stories.module.css";

export default {
  title: "Components/Navigation/Dropdown Menu",
  component: DropdownMenu,
} satisfies Meta<typeof DropdownMenu>;

function Movies() {
  const [message, setMessage] = useState(
    "Preview only. Choosing Delete leaves your files untouched.",
  );
  return (
    <Board title="Dropdown menu">
      {[
        { title: "Dune", year: 2021, available: true },
        { title: "Arrival", year: 2016, available: false },
      ].map(({ title, year, available }) => (
        <section key={title} className={styles.row}>
          <div>
            <h2>{title}</h2>
            <span>
              {year} · {available ? "Ready to watch" : "Downloading"}
            </span>
          </div>
          <DropdownMenu
            label={`More actions for ${title}`}
            actions={[
              {
                label: "Watch in Jellyfin",
                icon: Play,
                disabled: !available,
                onSelect: () => setMessage(`Watch ${title} in Jellyfin`),
              },
              {
                label: "View details",
                icon: Info,
                onSelect: () => setMessage(`View details for ${title}`),
              },
              {
                label: "Edit selection",
                icon: Settings2,
                onSelect: () => setMessage(`Edit selection for ${title}`),
              },
              {
                label: "Delete…",
                icon: Trash2,
                tone: "danger",
                onSelect: () =>
                  setMessage(
                    `Delete would open a confirmation for ${title}. No files were removed.`,
                  ),
              },
            ]}
          />
        </section>
      ))}
      <p aria-live="polite">{message}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Movies /> };
