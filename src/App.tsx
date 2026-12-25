import { MotionConfig } from "motion/react";
import { spring } from "./animations/springs";
import { Dock } from "./components/dock/Dock";
import { useDockStore } from "./stores/dockStore";

export default function App() {
  const loaded = useDockStore((state) => state.loaded);
  return (
    <MotionConfig reducedMotion="user" transition={spring}>
      {loaded && <Dock />}
    </MotionConfig>
  );
}
