import { create } from "zustand";
import { appMenu } from "../services/appMenu";
import { on } from "../services/dock";
import { applicationId } from "../utils/apps";

/** Notifications that came since each application was last in front. */
export const useBadgeStore = create<{ counts: Record<string, number> }>()(() => ({ counts: {} }));

export const useBadge = (id: string) => useBadgeStore(({ counts }) => counts[applicationId(id)] ?? 0);

/** Subscribes before reading the initial state so no change can be missed. */
export async function connectBadges(): Promise<void> {
  const { setState } = useBadgeStore;
  await on("dock:badges", (counts) => setState({ counts }));
  setState({ counts: (await appMenu.badges()) ?? {} });
}
