// Collects the licences of everything FluxDock ships with into
// THIRD-PARTY-NOTICES.txt. Run `npm run notices` after changing dependencies.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const json = (path) => JSON.parse(readFileSync(path, "utf8"));

/** Crates that end up in the program: no build scripts, macros or tests. */
function crates() {
  const output = execFileSync(
    "cargo",
    ["metadata", "--format-version=1", "--locked", "--offline", "--filter-platform=x86_64-pc-windows-msvc"],
    { cwd: join(root, "src-tauri"), maxBuffer: 1 << 28 },
  );
  const { packages, resolve } = JSON.parse(output);
  const byId = new Map(packages.map((item) => [item.id, item]));
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const isMacro = (id) => byId.get(id).targets.some((target) => target.kind.includes("proc-macro"));
  const seen = new Set([resolve.root]);
  for (const id of seen) {
    for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps) {
      if (kinds.some(({ kind }) => kind === null) && !isMacro(pkg)) seen.add(pkg);
    }
  }
  seen.delete(resolve.root);
  return [...seen].map((id) => {
    const { name, version, license, manifest_path: manifest } = byId.get(id);
    return { name, version, license, folder: dirname(manifest) };
  });
}

/** Packages that are bundled into the interface. */
function modules() {
  const found = new Map();
  const visit = (name, from) => {
    let folder = from;
    while (!existsSync(join(folder, "node_modules", name, "package.json"))) {
      if (folder === dirname(folder)) return;
      folder = dirname(folder);
    }
    folder = join(folder, "node_modules", name);
    if (found.has(folder)) return;
    const { version, license, dependencies = {} } = json(join(folder, "package.json"));
    found.set(folder, { name, version, license, folder });
    for (const next of Object.keys(dependencies)) visit(next, folder);
  };
  for (const name of Object.keys(json(join(root, "package.json")).dependencies)) visit(name, root);
  return [...found.values()];
}

const texts = (folder) =>
  readdirSync(folder)
    .filter((file) => /^(licen[cs]e|copying|notice|unlicense)/i.test(file) && !/\.(rs|html)$/i.test(file))
    .flatMap((file) => {
      try {
        return [readFileSync(join(folder, file), "utf8").replace(/\r/g, "").trim()];
      } catch {
        return []; // A folder of licences.
      }
    });

const all = [...crates(), ...modules()].sort((a, b) => a.name.localeCompare(b.name));
const users = new Map();
const silent = [];
for (const item of all) {
  const found = texts(item.folder);
  if (found.length === 0) silent.push(item);
  for (const text of found) users.set(text, [...(users.get(text) ?? []), item]);
}

/** Parts of its source code were adapted; those files say so at the top. */
const PIXELPERCH = `MIT License

Copyright (c) 2026 Rover1218

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const line = "=".repeat(78);
const label = ({ name, version, license }) => `${name} ${version} (${license ?? "see its repository"})`;
const sections = [...users].map(
  ([text, items]) => `${line}\n${items.map(label).join("\n")}\n${line}\n\n${text}\n`,
);
const LOBE_ICONS = PIXELPERCH.replace(/^Copyright .*$/m, "Copyright (c) 2023 LobeHub");
writeFileSync(
  join(root, "THIRD-PARTY-NOTICES.txt"),
  [
    "FluxDock includes the software listed here, under the licences that follow.\n" +
      "All of it but PixelPerch is unchanged. Its source code is at https://crates.io and https://www.npmjs.com.\n",
    `${line}\nPixelPerch (MIT), parts of which were adapted: https://github.com/Rover1218/PixelPerch\n${line}\n\n${PIXELPERCH}\n`,
    `${line}\nLobe Icons (MIT), the logos of the assistants: https://github.com/lobehub/lobe-icons\nThe logos belong to their owners and only point to their services.\n${line}\n\n${LOBE_ICONS}\n`,
    ...sections,
    `${line}\nPublished without a licence file, under the licence named here\n${line}\n\n${silent.map(label).join("\n")}\n`,
  ].join("\n"),
);
const kinds = new Map();
for (const { license } of all) kinds.set(license, (kinds.get(license) ?? 0) + 1);
console.log(`${all.length} packages, ${silent.length} without a licence file`);
for (const [kind, count] of [...kinds].sort((a, b) => b[1] - a[1])) console.log(`${count}\t${kind}`);
