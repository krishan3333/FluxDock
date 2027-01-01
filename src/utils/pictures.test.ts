import { describe, expect, it } from "vitest";
import { createPictures } from "./pictures";

function setUp(most = 10) {
  const asked: string[] = [];
  const answers = new Map<string, (bytes: ArrayBuffer | Error) => void>();
  const released: string[] = [];
  const pictures = createPictures<string>({
    name: (key) => key,
    fetch: (key) => {
      asked.push(key);
      return new Promise((resolve, reject) => {
        answers.set(key, (answer) => (answer instanceof Error ? reject(answer) : resolve(answer)));
      });
    },
    toUrl: (bytes) => `blob:${bytes.byteLength}`,
    release: (url) => released.push(url),
    most,
    atOnce: 2,
  });
  const answer = async (key: string, bytes: ArrayBuffer | Error) => {
    answers.get(key)?.(bytes);
    await new Promise((resolve) => setTimeout(resolve));
  };
  return { asked, pictures, answer, released };
}

describe("pictures", () => {
  it("loads a few at once, and those nobody waits for not at all", async () => {
    const { asked, pictures, answer } = setUp();
    let done = 0;
    const load = (key: string) => pictures.load(key, () => done++);
    load("a");
    load("b");
    const leave = load("c");
    load("d");
    load("a");
    expect(asked).toEqual(["a", "b"]);
    leave();
    await answer("a", new ArrayBuffer(1));
    expect(asked).toEqual(["a", "b", "d"]);
    expect(pictures.get("a")).toBe("blob:1");
    expect(pictures.get("c")).toBeUndefined();
    expect(done).toBe(2);
  });

  it("remembers that there is none, until told otherwise", async () => {
    const { pictures, answer } = setUp();
    pictures.load("a", () => {});
    pictures.load("b", () => {});
    await answer("a", new ArrayBuffer(0));
    expect(pictures.get("a")).toBeNull();
    pictures.forget("a");
    expect(pictures.get("a")).toBeUndefined();
  });

  it("lets go of the oldest", async () => {
    const { pictures, answer, released } = setUp(2);
    for (const [index, key] of ["a", "b", "c"].entries()) {
      pictures.load(key, () => {});
      await answer(key, new ArrayBuffer(index + 1));
    }
    expect(released).toEqual(["blob:1"]);
    expect(pictures.get("a")).toBeUndefined();
    expect(pictures.get("c")).toBe("blob:3");
  });
});
