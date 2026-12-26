import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { SegmentedControl } from "./SegmentedControl";

const meta = {
  title: "Components/Inputs/Segmented Control",
  component: SegmentedControl,
} satisfies Meta<typeof SegmentedControl>;
export default meta;

function Examples() {
  const [type, setType] = useState<"all" | "movies" | "series">("all");
  const [quality, setQuality] = useState<"720p" | "1080p" | "4K" | "Max">("1080p");
  return (
    <Board title="Segmented control">
      <Row title="Media type">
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
      </Row>
      <Row title="Quality">
        <SegmentedControl
          label="Quality"
          value={quality}
          onValueChange={setQuality}
          options={[
            { value: "720p", label: "720p" },
            { value: "1080p", label: "1080p" },
            { value: "4K", label: "4K" },
            { value: "Max", label: "Max" },
          ]}
        />
      </Row>
      <p>Use the arrow keys to change the selection within a group.</p>
    </Board>
  );
}
export const Overview: StoryObj = { render: () => <Examples /> };
