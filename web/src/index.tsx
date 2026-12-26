import { createRoot } from "react-dom/client";
import "./styles/theme.css";
import styles from "./index.module.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing Crabber root");

createRoot(root).render(
  <main className={`canvas ${styles.splash}`}>
    <img src="/crabber.svg" alt="" width="68" height="68" />
    Crabber
  </main>,
);
