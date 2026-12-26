import type { Meta, StoryObj } from "@storybook/react";
import { Link2, UserRound } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Input.stories.module.css";
import { TextInput } from "./TextInput";
export default { title: "Components/Inputs/Text Input", component: TextInput } satisfies Meta<
  typeof TextInput
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Text input">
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
