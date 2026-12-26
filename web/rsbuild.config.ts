import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";

export default defineConfig({
  plugins: [pluginReact()],
  html: { title: "Crabber", favicon: "./public/crabber.svg" },
  server: { host: "127.0.0.1" },
});
