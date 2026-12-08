/**
 * The test data fixtures and the raw record bytes the `dbn` CLI decodes from them,
 * used to check the binding returns the same bytes as the Rust library.
 */
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { zstdDecompressSync } from "node:zlib";

import { expect } from "vitest";

import type { DbnDecoder } from "../../index.js";

/** The root of the Cargo workspace that contains the `dbn` CLI. */
export const WORKSPACE_DIR = join(import.meta.dirname, "..", "..", "..");
export const DATA_DIR = join(WORKSPACE_DIR, "tests", "data");
/** The newest DBN version this binding decodes. */
const MAX_VERSION = 3;

export type UpgradePolicy = "asIs" | "upgradeToV3";
export const UPGRADE_POLICIES: readonly UpgradePolicy[] = ["asIs", "upgradeToV3"];

export interface Fixture {
  name: string;
  path: string;
  /** Whether the file is a fragment: records without a metadata header. */
  isFragment: boolean;
  isZstd: boolean;
  /** The DBN version of the records. */
  version: number;
}

const FIXTURE_PATTERN = /^(?<stem>.+?)\.dbn(?<frag>\.frag)?(?<zst>\.zst)?$/;
const VERSION_PATTERN = /\.v(?<version>\d+)$/;

/** Returns every DBN file in the test data directory, including DBN version 4. */
export function allFixtures(): Fixture[] {
  const fixtures: Fixture[] = [];
  for (const name of readdirSync(DATA_DIR).sort()) {
    const match = FIXTURE_PATTERN.exec(name);
    if (match?.groups == null) {
      continue; // legacy DBZ
    }
    const { stem, frag, zst } = match.groups;
    const path = join(DATA_DIR, name);
    const isFragment = frag != null;
    const isZstd = zst != null;
    // Fragments have no header, so their version is in the name or is the current one.
    const version = isFragment
      ? Number(VERSION_PATTERN.exec(stem!)?.groups?.version ?? MAX_VERSION)
      : readDbn(path)[3]!;
    fixtures.push({ name, path, isFragment, isZstd, version });
  }
  return fixtures;
}

/** Returns the fixtures the binding decodes: DBN versions 1 to 3. */
export function supportedFixtures(): Fixture[] {
  return allFixtures().filter((fixture) => fixture.version <= MAX_VERSION);
}

/** Returns the uncompressed contents of a fixture. */
export function readDbn(path: string): Buffer {
  const bytes = readFileSync(path);
  return path.endsWith(".zst") ? zstdDecompressSync(bytes) : bytes;
}

let builtCli: string | undefined;

/** Returns the path of the `dbn` CLI, which `build-cli.ts` builds before the tests. */
function cliPath(): string {
  if (builtCli == null) {
    const metadata = JSON.parse(
      execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], {
        cwd: WORKSPACE_DIR,
        encoding: "utf8",
      }),
    ) as { target_directory: string };
    const exe = process.platform === "win32" ? "dbn.exe" : "dbn";
    builtCli = join(metadata.target_directory, "debug", exe);
  }
  return builtCli;
}

/** Returns the raw record bytes the CLI decodes from `fixture` under `policy`. */
export function cliRecords(fixture: Fixture, policy: UpgradePolicy): Buffer {
  const args = [fixture.path, "--fragment"];
  if (fixture.isFragment) {
    args.push(fixture.isZstd ? "--input-zstd-fragment" : "--input-fragment");
    args.push("--input-dbn-version", String(fixture.version));
  }
  if (policy === "upgradeToV3") {
    args.push("--upgrade", "3");
  }
  return execFileSync(cliPath(), args, { maxBuffer: 256 * 1024 * 1024 });
}

/** The options that decode `fixture` under `policy`. */
export function decoderOptions(
  fixture: Fixture,
  policy: UpgradePolicy,
): ConstructorParameters<typeof DbnDecoder>[0] {
  return fixture.isFragment
    ? { upgradePolicy: policy, skipMetadata: true, inputVersion: fixture.version }
    : { upgradePolicy: policy };
}

/** Everything a decoder returned across its writes. */
export interface Decoded {
  metadata: ReturnType<DbnDecoder["write"]>["metadata"][];
  records: Buffer;
  count: number;
  /** The number of `write()` calls that returned records. */
  batches: number;
}

/** Writes `chunks` to `decoder` in order, then ends it. */
export function decodeChunks(decoder: DbnDecoder, chunks: Iterable<Uint8Array>): Decoded {
  const metadata: Decoded["metadata"] = [];
  const records: Buffer[] = [];
  let count = 0;
  let batches = 0;
  for (const chunk of chunks) {
    const out = decoder.write(chunk);
    if (out.metadata != null) {
      metadata.push(out.metadata);
    }
    if (out.count > 0) {
      records.push(out.records);
      batches += 1;
    } else {
      expect(out.records).toHaveLength(0);
    }
    count += out.count;
  }
  decoder.end();
  return { metadata, records: Buffer.concat(records), count, batches };
}

/** Splits `bytes` into chunks of `size` bytes. */
export function* chunksOf(bytes: Uint8Array, size: number): Generator<Uint8Array> {
  for (let pos = 0; pos < bytes.length; pos += size) {
    yield bytes.subarray(pos, pos + size);
  }
}

/** Counts the records in `bytes` by walking their `length` fields. */
export function countRecords(bytes: Uint8Array): number {
  let count = 0;
  for (let pos = 0; pos < bytes.length; pos += bytes[pos]! * 4) {
    expect(bytes[pos]).toBeGreaterThanOrEqual(4);
    count += 1;
  }
  return count;
}
