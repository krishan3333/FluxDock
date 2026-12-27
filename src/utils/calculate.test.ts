import { describe, expect, it } from "vitest";
import { calculate, formatNumber, tidy } from "./calculate";
import { convert } from "./convert";

const answer = (text: string) => {
  const value = calculate(text);
  return value === null ? null : tidy(value);
};

describe("sums", () => {
  it("follows the usual order", () => {
    expect(answer("2+3*4")).toBe(14);
    expect(answer("(2+3)*4")).toBe(20);
    expect(answer("-2^2")).toBe(-4);
    expect(answer("2^3^2")).toBe(512);
    expect(answer("2^-1")).toBe(0.5);
    expect(answer("10/4 - 1")).toBe(1.5);
    expect(answer("0.1+0.2")).toBe(0.3);
    expect(answer("3 × 4 ÷ 2 − 1")).toBe(5);
    expect(answer("2(3+1)")).toBe(8);
    expect(answer("3x4")).toBe(12);
  });

  it("reads percentages the way people mean them", () => {
    expect(answer("15% of 80")).toBe(12);
    expect(answer("200 + 10%")).toBe(220);
    expect(answer("200 - 10%")).toBe(180);
    expect(answer("50 * 10%")).toBe(5);
    expect(answer("10% + 5%")).toBe(0.15);
  });

  it("knows functions, constants and grouped digits", () => {
    expect(answer("sqrt(16) + 1")).toBe(5);
    expect(answer("2*pi")).toBe(tidy(2 * Math.PI));
    expect(answer("1,250.5 * 2")).toBe(2501);
    expect(answer("1,00,000 / 2")).toBe(50_000);
    expect(answer("(1+2")).toBe(3);
  });

  it("leaves everything else to the search", () => {
    for (const text of ["", "2048", "7-zip", "c++", "3d viewer", "e", "1+", "2 3", "3,5+1", "1/0", "sqrt 4",
      "constructor(1)", "1+toString(2)", "a-b", "(", "()", "%"]) {
      expect(calculate(text), text).toBeNull();
    }
    expect(calculate("(".repeat(50_000) + "1")).toBeNull();
  });

  it("writes numbers for reading", () => {
    expect(formatNumber(1234567.5, "en-US")).toBe("1,234,567.5");
    expect(formatNumber(1e21, "en-US")).toBe("1e+21");
    expect(formatNumber(0, "en-US")).toBe("0");
  });
});

describe("conversions", () => {
  const to = (text: string) => {
    const result = convert(text);
    return result && [Number(result.value.toFixed(3)), result.symbol];
  };

  it("converts between units of the same kind", () => {
    expect(to("5 km in miles")).toEqual([3.107, "mi"]);
    expect(to("5ft to cm")).toEqual([152.4, "cm"]);
    expect(to("10 in in cm")).toEqual([25.4, "cm"]);
    expect(to("72 f to c")).toEqual([22.222, "°C"]);
    expect(to("-40 °C in °F")).toEqual([-40, "°F"]);
    expect(to("0 c to kelvin")).toEqual([273.15, "K"]);
    expect(to("90 min in hours")).toEqual([1.5, "h"]);
    expect(to("8 fl oz to ml")).toEqual([236.588, "ml"]);
  });

  it("tells bits from bytes and thousands from 1024", () => {
    expect(to("100 Mb in MB")).toEqual([12.5, "MB"]);
    expect(to("1 gb in mb")).toEqual([1000, "MB"]);
    expect(to("1 GiB in MiB")).toEqual([1024, "MiB"]);
  });

  it("refuses what makes no sense", () => {
    for (const text of ["5 km in kg", "5 km", "paint in 3d", "-300 c to f", "5 things in cm", "1 in"]) {
      expect(convert(text), text).toBeNull();
    }
  });
});
