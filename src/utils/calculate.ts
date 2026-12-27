/** A number, and whether it was written as a percentage. */
interface Value {
  value: number;
  percent: boolean;
}

const FUNCTIONS: Record<string, (value: number) => number> = {
  sqrt: Math.sqrt,
  abs: Math.abs,
  round: Math.round,
  floor: Math.floor,
  ceil: Math.ceil,
  ln: Math.log,
  log: Math.log10,
};
const CONSTANTS: Record<string, number> = { pi: Math.PI, e: Math.E };
const TOKEN = /\s*(?:(\d[\d,]*(?:\.\d+)?|\.\d+)|([a-z]+)|(\*\*|[-+*/^%()×÷−]))/iy;
const SAME: Record<string, string> = { "×": "*", "÷": "/", "−": "-", "**": "^", x: "*" };
/** Deeper nesting is not arithmetic anybody types. */
const DEEPEST = 64;

/** Commas only between groups of digits, so that `3,5` is not read as 35. */
function readNumber(text: string): number | null {
  if (text.includes(",") && !/^\d{1,3}(,\d{2,3})*,\d{3}(\.\d+)?$/.test(text)) return null;
  return Number(text.replaceAll(",", ""));
}

function tokens(text: string): (number | string)[] | null {
  const found: (number | string)[] = [];
  TOKEN.lastIndex = 0;
  while (TOKEN.lastIndex < text.length) {
    const match = TOKEN.exec(text);
    if (!match) return null;
    if (match[1]) {
      const number = readNumber(match[1]);
      if (number === null) return null;
      found.push(number);
    } else {
      const word = match[0].trim().toLowerCase();
      found.push(SAME[word] ?? word);
    }
  }
  return found;
}

/**
 * Works out a sum, or returns `null` when the text is not one. Percentages mean
 * what people mean by them: `200 + 10%` is 220 and `15% of 80` is 12.
 */
export function calculate(text: string): number | null {
  const all = tokens(text.trim());
  // A number by itself is something to search for, not a question.
  if (!all || all.length < 2) return null;
  let at = 0;
  let depth = 0;
  const take = (token: string) => all[at] === token && !!++at;
  const plain = ({ value, percent }: Value) => (percent ? value / 100 : value);
  const fail = (): never => {
    throw new SyntaxError("Not a sum");
  };

  function sum(): Value {
    let left = product();
    for (;;) {
      const sign = take("+") ? 1 : take("-") ? -1 : 0;
      if (!sign) return left;
      const right = product();
      if (right.percent && !left.percent) {
        left = { value: left.value * (1 + (sign * right.value) / 100), percent: false };
      } else if (left.percent && right.percent) {
        left = { value: left.value + sign * right.value, percent: true };
      } else {
        left = { value: plain(left) + sign * plain(right), percent: false };
      }
    }
  }

  function product(): Value {
    let left = signed();
    for (;;) {
      if (take("*") || take("of") || all![at] === "(") {
        left = { value: plain(left) * plain(signed()), percent: false };
      } else if (take("/")) {
        left = { value: plain(left) / plain(signed()), percent: false };
      } else {
        return left;
      }
    }
  }

  // `-2^2` is -4, as in mathematics.
  function signed(): Value {
    if (++depth > DEEPEST) fail();
    const negative = take("-");
    if (!negative) take("+");
    const value = negative ? signed() : power();
    depth--;
    return negative ? { ...value, value: -value.value } : value;
  }

  function power(): Value {
    const base = operand();
    if (!take("^")) return base;
    return { value: plain(base) ** plain(signed()), percent: false };
  }

  function operand(): Value {
    const token = all![at++];
    let value: number;
    if (typeof token === "number") value = token;
    else if (token === "(") value = group();
    else if (token !== undefined && Object.hasOwn(CONSTANTS, token)) value = CONSTANTS[token]!;
    else if (token !== undefined && Object.hasOwn(FUNCTIONS, token) && take("(")) {
      value = FUNCTIONS[token]!(group());
    } else return fail();
    return { value, percent: take("%") };
  }

  function group(): number {
    const inner = plain(sum());
    // The last brackets may still be on their way.
    if (!take(")") && at < all!.length) fail();
    return inner;
  }

  try {
    const result = plain(sum());
    return at === all.length && Number.isFinite(result) ? result : null;
  } catch (error) {
    if (error instanceof SyntaxError) return null;
    throw error;
  }
}

/** Without the noise of binary fractions: 0.1 + 0.2 is 0.3. */
export function tidy(value: number): number {
  return Number(value.toPrecision(12));
}

/** For reading. What is copied is the bare number, which other programs accept. */
export function formatNumber(value: number, locale?: string): string {
  const size = Math.abs(value);
  if (size !== 0 && (size >= 1e15 || size < 1e-6)) return String(tidy(value));
  return tidy(value).toLocaleString(locale, { maximumFractionDigits: 10 });
}
