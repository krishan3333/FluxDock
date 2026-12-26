import { MotionConfig } from "motion/react";
import type { ReactNode } from "react";
import { useAppearance } from "./hooks/useAppearance";
import { useMotionTokens } from "./hooks/useShape";
import { useDockStore } from "./stores/dockStore";

/** Draws nothing until the preferences are known. */
export function Root({ children }: { children: ReactNode }) {
  const loaded = useDockStore((state) => state.loaded);
  return loaded && <Styled>{children}</Styled>;
}

function Styled({ children }: { children: ReactNode }) {
  useAppearance();
  const { spring } = useMotionTokens();
  const calm = useDockStore(({ preferences }) => preferences.reduceMotion || preferences.performanceMode);
  return (
    <MotionConfig reducedMotion={calm ? "always" : "user"} transition={spring}>
      {children}
    </MotionConfig>
  );
}
