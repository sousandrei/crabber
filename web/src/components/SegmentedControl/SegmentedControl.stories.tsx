import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { SegmentedControl } from "./SegmentedControl";

const meta = { title: "Controls/Segmented Control", component: SegmentedControl } satisfies Meta<
  typeof SegmentedControl
>;
export default meta;

function MediaFilter() {
  const [type, setType] = useState<"all" | "movies" | "series">("all");
  return (
    <main style={{ padding: "clamp(16px,5vw,64px)" }}>
      <h1 style={{ font: "3rem var(--display)", margin: "0 0 24px" }}>Media type</h1>
      <SegmentedControl
        label="Media type"
        value={type}
        onValueChange={setType}
        options={[
          { value: "all", label: "All" },
          { value: "movies", label: "Movies" },
          { value: "series", label: "Series" },
        ]}
      />
    </main>
  );
}

export const Overview: StoryObj = { render: () => <MediaFilter /> };
