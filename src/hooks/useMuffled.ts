import { useEffect } from "react";
import { muffle } from "../stores/islandStore";
import type { Glance } from "../utils/island";

/** Keeps the island from announcing what a slider on screen already shows. */
export function useMuffled(kind: Glance) {
  useEffect(() => muffle(kind), [kind]);
}
