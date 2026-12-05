/**
 * Minimal ambient typings for the Node built-ins used by *tests only*.
 *
 * The spike's devDependency set deliberately has no `@types/node` (the pnpm
 * store on this host is offline), and production code must not touch Node fs.
 * `src/lib/discovery.test.ts` needs real filesystem access to prove that a
 * descriptor dropped into a temp directory is discovered without any source
 * edit, so exactly the functions it uses are declared here.
 */

declare module "node:fs" {
  export function mkdtempSync(prefix: string): string;
  export function mkdirSync(path: string, options?: { recursive?: boolean }): void;
  export function writeFileSync(path: string, data: string): void;
  export function readFileSync(path: string, encoding: "utf8"): string;
  export function readdirSync(path: string): string[];
  export function statSync(path: string): { isDirectory(): boolean };
}

declare module "node:os" {
  export function tmpdir(): string;
}

declare module "node:path" {
  export function join(...parts: string[]): string;
  export function dirname(path: string): string;
  export function resolve(...parts: string[]): string;
}

declare module "node:crypto" {
  export interface Hash {
    update(data: string): Hash;
    digest(encoding: "hex"): string;
  }
  export function createHash(algorithm: string): Hash;
}

declare module "node:url" {
  export function fileURLToPath(url: string): string;
}
