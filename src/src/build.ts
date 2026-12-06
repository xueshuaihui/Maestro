/**
 * Build identity for the desktop front-end.
 *
 * NodeNext resolution: no build tooling, no framework. The scaffold only pins
 * the value object every later feature needs, plus its invariants.
 */

export type Channel = "dev" | "beta" | "stable";

export interface BuildInfo {
  readonly name: string;
  readonly version: string;
  readonly channel: Channel;
}

export class BuildInfoError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "BuildInfoError";
  }
}

const CHANNELS: readonly Channel[] = ["dev", "beta", "stable"];

export function isChannel(value: string): value is Channel {
  return (CHANNELS as readonly string[]).includes(value);
}

/**
 * Validate a build descriptor. Throws instead of returning a partial object so
 * an invalid channel can never reach the UI.
 */
export function makeBuildInfo(name: string, version: string, channel: string): BuildInfo {
  if (name.trim().length === 0) {
    throw new BuildInfoError("build name is empty");
  }
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new BuildInfoError(`build version must be MAJOR.MINOR.PATCH: ${version}`);
  }
  if (!isChannel(channel)) {
    throw new BuildInfoError(`unknown release channel: ${channel}`);
  }
  return { name, version, channel };
}

export function describeBuild(info: BuildInfo): string {
  return `${info.name} ${info.version} (${info.channel})`;
}
