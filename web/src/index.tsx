import { setupI18n } from "@lingui/core";
import { I18nProvider } from "@lingui/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { createRoot } from "react-dom/client";
import { SessionGate } from "./features/access/SessionGate";
import { preferredTheme } from "./features/navigation/theme";
import { router } from "./routes/router";
import "./styles/theme.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing Crabber root");

const i18n = setupI18n({ locale: "en", messages: { en: {} } });
document.documentElement.dataset.theme = preferredTheme();
document.documentElement.lang = i18n.locale;
const bootstrap = new QueryClient({ defaultOptions: { queries: { retry: false } } });

createRoot(root).render(
  <I18nProvider i18n={i18n}>
    <QueryClientProvider client={bootstrap}>
      <div className="canvas">
        <SessionGate>
          <RouterProvider router={router} />
        </SessionGate>
      </div>
    </QueryClientProvider>
  </I18nProvider>,
);
