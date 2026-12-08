import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { compileValidators } from "../src/compile";
import type { Validate } from "../src/index";

/** `document`'s validators as a consumer's build writes them, imported back. */
export async function validatorsOf(document: object, name: string): Promise<Record<string, Validate>> {
  const dir = join(dirname(fileURLToPath(import.meta.url)), ".gen");
  mkdirSync(dir, { recursive: true });
  const file = join(dir, `${name}.ts`);
  writeFileSync(file, compileValidators(document));
  return ((await import(pathToFileURL(file).href)) as { validators: Record<string, Validate> }).validators;
}
