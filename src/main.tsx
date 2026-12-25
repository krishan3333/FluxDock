import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { connectDock } from "./stores/dockStore";
import { connectIsland } from "./stores/islandStore";
import "./styles/index.css";

document.addEventListener("contextmenu", (event) => event.preventDefault());
document.addEventListener("dragstart", (event) => event.preventDefault());

connectDock().catch((error: unknown) => console.error("Could not connect to FluxDock", error));
connectIsland().catch((error: unknown) => console.error("Could not connect the island", error));

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
