import { defineConfig } from "@rsbuild/core";
import { pluginReact } from "@rsbuild/plugin-react";

const api = process.env.CRABBER_API_ORIGIN ?? "http://127.0.0.1:2722";

export default defineConfig({
  plugins: [pluginReact()],
  html: { title: "Crabber", favicon: "./public/crabber.svg" },
  server: {
    host: "127.0.0.1",
    proxy: { "/crabber.v1.": api, "/signin-background": api },
  },
});
