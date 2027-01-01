import { describe, expect, it } from "vitest";
import { aimAt, landingAt, useDropStore } from "./dropStore";

/** Just enough of an element. */
const inside = (dataset: Record<string, string>) =>
  ({ closest: () => ({ dataset }) }) as unknown as Element;

describe("drops", () => {
  it("land on an application, on the bin, or else on the shelf", () => {
    expect(landingAt(inside({ app: "exe:a|4" }))).toEqual({ kind: "app", id: "exe:a|4" });
    expect(landingAt(inside({ bin: "" }))).toEqual({ kind: "bin" });
    expect(landingAt({ closest: () => null } as unknown as Element)).toEqual({ kind: "shelf" });
    expect(landingAt(null)).toEqual({ kind: "shelf" });
  });

  it("change the target only when it is another one", () => {
    aimAt({ kind: "app", id: "a" });
    const { target } = useDropStore.getState();
    aimAt({ kind: "app", id: "a" });
    expect(useDropStore.getState().target).toBe(target);
    aimAt({ kind: "app", id: "b" });
    expect(useDropStore.getState().target).toEqual({ kind: "app", id: "b" });
    aimAt(null);
    expect(useDropStore.getState().target).toBeNull();
  });
});
