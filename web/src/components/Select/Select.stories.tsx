import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Select } from "./Select";

export default { title: "Components/Inputs/Select", component: Select } satisfies Meta<
  typeof Select
>;

const qualities = ["720p", "1080p", "4K", "Max"].map((value) => ({ value, label: value }));
const languages = [
  "Original",
  "English",
  "Español",
  "Français",
  "Italiano",
  "日本語",
  "Português (Brasil)",
  "Português (Portugal)",
].map((value) => ({ value, label: value }));

function Preferences() {
  const [quality, setQuality] = useState("1080p");
  const [language, setLanguage] = useState("Original");
  const width = "min(100%, 22rem)";
  return (
    <Board title="Select">
      <Row title="Video">
        <div style={{ width }}>
          <Select label="Quality" value={quality} options={qualities} onValueChange={setQuality} />
        </div>
      </Row>
      <Row title="Audio">
        <div style={{ width }}>
          <Select
            label="Language"
            value={language}
            options={languages}
            onValueChange={setLanguage}
          />
        </div>
      </Row>
      <Row title="Disabled">
        <div style={{ width }}>
          <Select
            disabled
            label="Quality"
            value={quality}
            options={qualities}
            onValueChange={setQuality}
          />
        </div>
      </Row>
      <p>
        Open Language and type “Port” to jump to Portuguese. Press Enter to select or Escape to
        cancel.
      </p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Preferences /> };

function Narrow() {
  const [value, setValue] = useState<"first" | "second" | "third">("first");
  return (
    <Board title="Narrow field">
      <div style={{ width: "min(100%, 12rem)" }}>
        <Select
          label="Audio track"
          value={value}
          onValueChange={setValue}
          options={[
            { value: "first", label: "Original language with audio description" },
            { value: "second", label: "English (unavailable)", disabled: true },
            { value: "third", label: "Português (Brasil)" },
          ]}
        />
      </div>
    </Board>
  );
}
export const LongLabels: StoryObj = { render: () => <Narrow /> };
