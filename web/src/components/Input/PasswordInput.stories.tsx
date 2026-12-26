import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Input.stories.module.css";
import { PasswordInput } from "./PasswordInput";

export default {
  title: "Components/Inputs/Password Input",
  component: PasswordInput,
} satisfies Meta<typeof PasswordInput>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Password input">
      <Row title="Sign in">
        <div className={styles.example}>
          <PasswordInput label="Jellyfin password" />
        </div>
      </Row>
      <Row title="Error">
        <div className={styles.example}>
          <PasswordInput label="Password" error="Enter your password to sign in." />
        </div>
      </Row>
      <Row title="Disabled">
        <div className={styles.example}>
          <PasswordInput label="Password" disabled />
        </div>
      </Row>
    </Board>
  ),
};
