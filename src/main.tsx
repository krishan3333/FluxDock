import { type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/index.css";

document.addEventListener("contextmenu", (event) => event.preventDefault());
document.addEventListener("dragstart", (event) => event.preventDefault());

/** Both windows use this page, and load only the code for their own part. */
async function start() {
  const isSettings = window.location.hash === "#settings";
  const { connect, view } = isSettings ? await import("./settings") : await import("./dock");
  connect();
  const root = createRoot(document.getElementById("root")!);
  root.render(<StrictMode>{view satisfies ReactNode}</StrictMode>);
}

void start();
