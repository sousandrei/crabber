import type { Meta, StoryObj } from "@storybook/react";
import { NavigationBar } from "./NavigationBar";
import { NavigationExample } from "./NavigationExample";

export default {
  title: "Patterns/Navigation/Navigation Bar",
  component: NavigationBar,
} satisfies Meta<typeof NavigationBar>;

export const Overview: StoryObj = { render: () => <NavigationExample /> };
export const MobileTop: StoryObj = { render: () => <NavigationExample top /> };
export const Viewer: StoryObj = { render: () => <NavigationExample viewer /> };
