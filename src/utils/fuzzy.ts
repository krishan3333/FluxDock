/** Lower case without accents, so that `é` is found by typing `e`. */
export function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

const isWordStart = (text: string, index: number) =>
  index === 0 || !/[\p{L}\p{N}]/u.test(text[index - 1]!);

/**
 * How well a name matches what was typed, or `null` when it does not. Whole
 * pieces beat scattered letters, and the start of a word beats its middle, so
 * `vsc` finds Visual Studio Code and `note` puts Notepad above OneNote.
 */
export function score(query: string, name: string): number | null {
  const typed = fold(query).trim();
  const text = fold(name);
  if (!typed) return 0;

  // Shorter names are closer to what was typed.
  const brevity = -text.length / 100;
  for (let at = text.indexOf(typed); at >= 0; at = text.indexOf(typed, at + 1)) {
    if (at === 0) return (text.length === typed.length ? 400 : 300) + brevity;
    if (isWordStart(text, at)) return 200 + brevity;
  }
  if (text.includes(typed)) return 100 + brevity;

  const letters = [...typed].filter((letter) => letter !== " ");
  return scattered(letters, text, true) ?? scattered(letters, text, false);

  function scattered(letters: string[], text: string, initialsOnly: boolean): number | null {
    let from = 0;
    let gaps = 0;
    let previous = -1;
    for (const letter of letters) {
      let at = text.indexOf(letter, from);
      // In the strict pass a letter must continue a run or start a word.
      while (initialsOnly && at >= 0 && at !== previous + 1 && !isWordStart(text, at)) {
        at = text.indexOf(letter, at + 1);
      }
      if (at < 0) return null;
      if (previous >= 0 && at > previous + 1) gaps++;
      previous = at;
      from = at + letter.length;
    }
    if (initialsOnly) return 60 - gaps + brevity;
    // Letters strewn across a name are a coincidence, not a match.
    return gaps <= Math.max(1, letters.length / 3) ? 20 - gaps + brevity : null;
  }
}

/** The matches, best first; equally good ones keep their order. */
export function search<T extends { name: string }>(query: string, items: readonly T[]): T[] {
  return items
    .flatMap((item) => {
      const points = score(query, item.name);
      return points === null ? [] : [{ item, points }];
    })
    .sort((a, b) => b.points - a.points)
    .map(({ item }) => item);
}
