import type { Meta, StoryObj } from "@storybook/react";
import { NavigationBar } from "./NavigationBar";
import { NavigationExample } from "./NavigationExample";

export default {
  title: "Patterns/Navigation/Navigation Bar",
  component: NavigationBar,
} satisfies Meta<typeof NavigationBar>;

export const Overview: StoryObj = { render: () => <NavigationExample /> };
const phone = {
  parameters: {
    viewport: {
      options: {
        phone: { name: "Phone", styles: { width: "390px", height: "700px" }, type: "mobile" },
      },
    },
  },
  globals: { viewport: { value: "phone", isRotated: false } },
} as const;

export const MobileBottom: StoryObj = { ...phone, render: () => <NavigationExample /> };
export const MobileTop: StoryObj = { ...phone, render: () => <NavigationExample top /> };

export const Viewer: StoryObj = { render: () => <NavigationExample viewer /> };
