import { tidy } from "./calculate";

type Kind = "length" | "mass" | "temperature" | "data" | "time" | "speed" | "area" | "volume";

interface Unit {
  kind: Kind;
  symbol: string;
  /** How many of the kind's base unit one of these is. */
  size: number;
  /** Added after scaling, for temperatures. */
  offset?: number;
}

const units = new Map<string, Unit>();

function define(kind: Kind, symbol: string, size: number, names: string, offset?: number) {
  for (const name of [symbol, ...names.split(" ")]) units.set(name, { kind, symbol, size, offset });
}

define("length", "mm", 0.001, "millimeter millimeters millimetre millimetres");
define("length", "cm", 0.01, "centimeter centimeters centimetre centimetres");
define("length", "m", 1, "meter meters metre metres");
define("length", "km", 1000, "kilometer kilometers kilometre kilometres");
define("length", "in", 0.0254, "inch inches");
define("length", "ft", 0.3048, "foot feet");
define("length", "yd", 0.9144, "yard yards");
define("length", "mi", 1609.344, "mile miles");
define("mass", "mg", 1e-6, "milligram milligrams");
define("mass", "g", 0.001, "gram grams");
define("mass", "kg", 1, "kilo kilos kilogram kilograms");
define("mass", "t", 1000, "tonne tonnes");
define("mass", "oz", 0.028349523125, "ounce ounces");
define("mass", "lb", 0.45359237, "lbs pound pounds");
define("mass", "st", 6.35029318, "stone stones");
define("temperature", "°C", 1, "c celsius centigrade", 273.15);
define("temperature", "°F", 5 / 9, "f fahrenheit", 459.67 * (5 / 9));
define("temperature", "K", 1, "k kelvin", 0);
define("data", "bit", 1 / 8, "bits");
define("data", "B", 1, "byte bytes");
for (const [index, letter] of ["K", "M", "G", "T", "P"].entries()) {
  const lower = letter.toLowerCase();
  define("data", `${letter}B`, 1000 ** (index + 1), `${lower}b`);
  define("data", `${letter}iB`, 1024 ** (index + 1), `${lower}ib`);
  // Written exactly like this it means bits, as in the speed of a connection.
  define("data", `${letter}b`, 1000 ** (index + 1) / 8, `${lower}bit ${letter}bit`);
}
define("time", "ms", 0.001, "millisecond milliseconds");
define("time", "s", 1, "sec secs second seconds");
define("time", "min", 60, "mins minute minutes");
define("time", "h", 3600, "hr hrs hour hours");
define("time", "days", 86_400, "d day");
define("time", "weeks", 604_800, "wk week");
define("speed", "m/s", 1, "mps");
define("speed", "km/h", 1 / 3.6, "kmh kph kmph");
define("speed", "mph", 0.44704, "mi/h");
define("speed", "kn", 1852 / 3600, "knot knots");
define("area", "m²", 1, "m2 sqm");
define("area", "ft²", 0.09290304, "ft2 sqft");
define("area", "km²", 1e6, "km2 sqkm");
define("area", "ha", 10_000, "hectare hectares");
define("area", "acres", 4046.8564224, "acre");
define("volume", "ml", 0.001, "milliliter milliliters millilitre millilitres");
define("volume", "l", 1, "liter liters litre litres");
define("volume", "gal", 3.785411784, "gallon gallons");
define("volume", "cups", 0.2365882365, "cup");
define("volume", "fl oz", 0.0295735295625, "floz");

const find = (name: string) => units.get(name) ?? units.get(name.toLowerCase());

const QUESTION = /^(-?(?:\d+(?:\.\d+)?|\.\d+))\s*°?\s*([^\s\d][^\s]*(?:\s+oz)?)\s+(?:in|to|as|into)\s+°?\s*(\S+(?:\s+oz)?)$/i;

export interface Conversion {
  value: number;
  symbol: string;
}

/** Answers `5 km in miles`, or returns `null` when that is not the question. */
export function convert(text: string): Conversion | null {
  const [, amount, fromName, toName] = QUESTION.exec(text.trim()) ?? [];
  if (!amount || !fromName || !toName) return null;
  const from = find(fromName);
  const to = find(toName);
  if (!from || !to || from.kind !== to.kind) return null;
  const base = Number(amount) * from.size + (from.offset ?? 0);
  // Nothing is colder than this.
  if (from.kind === "temperature" && base < -1e-9) return null;
  return { value: tidy((base - (to.offset ?? 0)) / to.size), symbol: to.symbol };
}
