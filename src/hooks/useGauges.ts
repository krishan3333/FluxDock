import { useEffect } from "react";
import { gauges } from "../services/gauges";
import { useOnScreen } from "./useAutoHide";

/** Looks at the keyboard language and the network speed only while someone can see them. */
export function useGauges(language: boolean, speed: boolean) {
  const onScreen = useOnScreen();
  const [watchLanguage, watchSpeed] = [onScreen && language, onScreen && speed];
  const on = watchLanguage || watchSpeed;
  useEffect(() => {
    if (!on) return;
    gauges.watch(watchLanguage, watchSpeed).catch((error: unknown) => {
      console.error("Could not watch the widgets", error);
    });
  }, [on, watchLanguage, watchSpeed]);
  useEffect(() => {
    if (!on) return;
    return () => void gauges.watch(false, false).catch(() => undefined);
  }, [on]);
}
