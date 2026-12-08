import { readFileSync } from "node:fs";
import { join } from "node:path";
import { zstdCompressSync } from "node:zlib";

import { describe, expect, it } from "vitest";

import { DbnDecoder } from "../index.js";

type DbnError = Error & { code: string };
import {
  allFixtures,
  chunksOf,
  cliRecords,
  countRecords,
  DATA_DIR,
  decodeChunks,
  decoderOptions,
  readDbn,
  supportedFixtures,
  UPGRADE_POLICIES,
} from "./helpers/fixtures.js";

function catchError(fn: () => unknown): DbnError {
  try {
    fn();
  } catch (err) {
    expect(err).toBeInstanceOf(Error);
    return err as DbnError;
  }
  throw new Error("expected function to throw");
}

/** Returns the records of a DBN file, after its metadata header. */
function recordsOf(dbn: Buffer): Buffer {
  return dbn.subarray(8 + dbn.readUInt32LE(4));
}

const MBO_V3 = readDbn(join(DATA_DIR, "test_data.mbo.v3.dbn.zst"));
const MBO_V3_RECORDS = recordsOf(MBO_V3);
/** The length of an MBO record. */
const MBO_LEN = MBO_V3_RECORDS[0]! * 4;

describe("DbnDecoder fixtures", () => {
  const fixtures = supportedFixtures();

  it("finds the fixtures", () => {
    expect(fixtures.length).toBeGreaterThan(50);
    expect(fixtures.some((f) => f.version === 1)).toBe(true);
    expect(fixtures.some((f) => f.isFragment && f.isZstd)).toBe(true);
  });

  describe.each(fixtures.map((f) => [f.name, f] as const))("%s", (_, fixture) => {
    const input = readFileSync(fixture.path);

    it.each(UPGRADE_POLICIES)("%s: matches the dbn CLI in one write", (policy) => {
      const expected = cliRecords(fixture, policy);
      const decoded = decodeChunks(new DbnDecoder(decoderOptions(fixture, policy)), [input]);
      expect(decoded.records.equals(expected)).toBe(true);
      expect(decoded.count).toBe(countRecords(expected));
      expect(decoded.batches).toBeLessThanOrEqual(1);
      expect(decoded.metadata).toHaveLength(fixture.isFragment ? 0 : 1);
      if (!fixture.isFragment) {
        const version = policy === "upgradeToV3" ? 3 : fixture.version;
        expect(decoded.metadata[0]!.version).toBe(version);
      }
    });

    it.each(UPGRADE_POLICIES)("%s: is the same written a byte at a time", (policy) => {
      const whole = decodeChunks(new DbnDecoder(decoderOptions(fixture, policy)), [input]);
      const bytewise = decodeChunks(
        new DbnDecoder(decoderOptions(fixture, policy)),
        chunksOf(input, 1),
      );
      expect(bytewise.records.equals(whole.records)).toBe(true);
      expect(bytewise.count).toBe(whole.count);
      expect(bytewise.metadata).toEqual(whole.metadata);
    });
  });

  it.each(allFixtures().filter((f) => f.version === 4 && !f.isFragment).map((f) => f.name))(
    "rejects DBN version 4 input: %s",
    (name) => {
      const err = catchError(() => new DbnDecoder().write(readFileSync(join(DATA_DIR, name))));
      expect(err.code).toBe("ERR_DBN_DECODE");
    },
  );
});

describe("DbnDecoder metadata", () => {
  const mappings = [
    {
      rawSymbol: "ESH1",
      intervals: [{ startDate: "2020-12-28", endDate: "2020-12-29", symbol: "5482" }],
    },
  ];

  it("is a plain object with every field", () => {
    const { metadata } = new DbnDecoder().write(MBO_V3);
    expect(metadata).toStrictEqual({
      version: 3,
      dataset: "GLBX.MDP3",
      schema: 0,
      start: 1609160400000000000n,
      end: 1609200000000000000n,
      limit: 2n,
      stypeIn: 1,
      stypeOut: 0,
      tsOut: false,
      symbolCstrLen: 71,
      symbols: ["ESH1"],
      partial: [],
      notFound: [],
      mappings,
    });
  });

  it("is upgraded with the records", () => {
    const v1 = readFileSync(join(DATA_DIR, "test_data.mbo.v1.dbn.zst"));
    const upgraded = new DbnDecoder({ upgradePolicy: "upgradeToV3" }).write(v1).metadata!;
    const asIs = new DbnDecoder({ upgradePolicy: "asIs" }).write(v1).metadata!;
    expect(upgraded).toMatchObject({ version: 3, symbolCstrLen: 71, mappings });
    expect(asIs).toMatchObject({ version: 1, symbolCstrLen: 22, mappings });
  });

  it("leaves optional fields undefined when they're null", () => {
    const nulls = Buffer.from(MBO_V3);
    nulls.writeUInt16LE(0xffff, 24); // schema
    nulls.fill(0, 34, 50); // end and limit
    nulls[50] = 0xff; // stypeIn
    const { metadata } = new DbnDecoder().write(nulls);
    expect(metadata!.schema).toBeUndefined();
    expect(metadata!.end).toBeUndefined();
    expect(metadata!.limit).toBeUndefined();
    expect(metadata!.stypeIn).toBeUndefined();
  });

  it("is returned once, before the records", () => {
    const dec = new DbnDecoder();
    const header = MBO_V3.subarray(0, MBO_V3.length - MBO_V3_RECORDS.length);
    const first = dec.write(header);
    expect(first.metadata?.dataset).toBe("GLBX.MDP3");
    expect(first.count).toBe(0);
    expect(first.records).toHaveLength(0);
    const second = dec.write(MBO_V3_RECORDS);
    expect(second.metadata).toBeUndefined();
    expect(second.count).toBe(2);
  });
});

describe("DbnDecoder output", () => {
  it("returns empty records and a zero count until a record is complete", () => {
    const dec = new DbnDecoder({ skipMetadata: true });
    const partial = dec.write(MBO_V3_RECORDS.subarray(0, MBO_LEN - 1));
    expect(partial.count).toBe(0);
    expect(partial.records).toHaveLength(0);
    const out = dec.write(MBO_V3_RECORDS.subarray(MBO_LEN - 1, MBO_LEN));
    expect(out.count).toBe(1);
    expect(out.records.equals(MBO_V3_RECORDS.subarray(0, MBO_LEN))).toBe(true);
  });

  it.each(UPGRADE_POLICIES)("%s: returns every record of a large write", (upgradePolicy) => {
    // More records than the decoder takes from the state machine at once, and more
    // bytes than it passes to it at once, with a record straddling the boundary
    const n = 10_000;
    const input = Buffer.concat(Array.from({ length: n }, () => MBO_V3_RECORDS));
    const out = new DbnDecoder({ skipMetadata: true, inputVersion: 3, upgradePolicy }).write(
      input,
    );
    expect(out.count).toBe(2 * n);
    expect(out.records.equals(input)).toBe(true);
  });

  it("keeps earlier buffers valid after later writes", () => {
    const dec = new DbnDecoder({ skipMetadata: true });
    const first = dec.write(MBO_V3_RECORDS.subarray(0, MBO_LEN)).records;
    const copy = Buffer.from(first);
    dec.write(MBO_V3_RECORDS.subarray(MBO_LEN));
    expect(first.equals(copy)).toBe(true);
  });

  it("passes an unknown rtype through between known records", () => {
    const unknown = Buffer.alloc(24);
    unknown[0] = unknown.length / 4;
    unknown[1] = 0xee;
    unknown.fill(0xab, 16);
    const input = Buffer.concat([
      MBO_V3_RECORDS.subarray(0, MBO_LEN),
      unknown,
      MBO_V3_RECORDS.subarray(MBO_LEN),
    ]);
    for (const upgradePolicy of UPGRADE_POLICIES) {
      const out = new DbnDecoder({ skipMetadata: true, upgradePolicy }).write(input);
      expect(out.count).toBe(3);
      expect(out.records.equals(input)).toBe(true);
    }
  });

  it("decodes zstd split across writes and frames", () => {
    const frames = Buffer.concat([
      zstdCompressSync(MBO_V3.subarray(0, 100)),
      zstdCompressSync(MBO_V3.subarray(100)),
    ]);
    const decoded = decodeChunks(new DbnDecoder(), chunksOf(frames, 3));
    expect(decoded.records.equals(MBO_V3_RECORDS)).toBe(true);
  });
});

describe("DbnDecoder errors", () => {
  it("returns records decoded before an error, then throws on the next call", () => {
    const bad = Buffer.alloc(16); // a length of 0 is invalid
    const dec = new DbnDecoder({ skipMetadata: true });
    const out = dec.write(Buffer.concat([MBO_V3_RECORDS, bad]));
    expect(out.count).toBe(2);
    expect(out.records.equals(MBO_V3_RECORDS)).toBe(true);
    const err = catchError(() => dec.write(Buffer.alloc(0)));
    expect(err.code).toBe("ERR_DBN_DECODE");
    // The error sticks
    expect(catchError(() => dec.write(MBO_V3_RECORDS)).message).toBe(err.message);
    expect(catchError(() => dec.end()).message).toBe(err.message);
  });

  it.each([
    ["in one write", (input: Buffer, _: number) => [input]],
    ["split at the frame boundary", (input: Buffer, split: number) => [
      input.subarray(0, split),
      input.subarray(split),
    ]],
    ["a byte at a time", (input: Buffer, _: number) => [...chunksOf(input, 1)]],
  ])("returns records decompressed before a corrupt zstd frame %s", (_, split) => {
    const valid = zstdCompressSync(MBO_V3);
    // A frame header followed by garbage
    const corrupt = Buffer.concat([valid.subarray(0, 4), Buffer.alloc(32, 0xff)]);
    const dec = new DbnDecoder();
    let count = 0;
    const records: Buffer[] = [];
    let err: DbnError | undefined;
    for (const chunk of split(Buffer.concat([valid, corrupt]), valid.length)) {
      try {
        const out = dec.write(chunk);
        count += out.count;
        records.push(out.records);
      } catch (e) {
        err = e as DbnError;
        break;
      }
    }
    err ??= catchError(() => dec.end());
    expect(count).toBe(2);
    expect(Buffer.concat(records).equals(MBO_V3_RECORDS)).toBe(true);
    expect(err.code).toBe("ERR_DBN_IO");
  });

  it("throws immediately when an error comes before any record", () => {
    const err = catchError(() => new DbnDecoder().write(Buffer.from("DBX\x03garbage")));
    expect(err.code).toBe("ERR_DBN_DECODE");
  });

  it("throws a typed error for an invalid header", () => {
    const corrupt = Buffer.from(MBO_V3);
    corrupt[3] = 9; // unsupported version
    const err = catchError(() => new DbnDecoder().write(corrupt));
    expect(err.code).toBe("ERR_DBN_DECODE");
    expect(err.message).toMatch(/version/i);
  });

  it("end() throws on a partial record", () => {
    const dec = new DbnDecoder();
    dec.write(MBO_V3.subarray(0, MBO_V3.length - 1));
    expect(catchError(() => dec.end()).code).toBe("ERR_DBN_DECODE");
  });

  it("end() throws on partial metadata", () => {
    const dec = new DbnDecoder();
    dec.write(MBO_V3.subarray(0, 20));
    expect(catchError(() => dec.end()).code).toBe("ERR_DBN_DECODE");
  });

  it("end() throws on an empty stream that should have metadata", () => {
    expect(catchError(() => new DbnDecoder().end()).code).toBe("ERR_DBN_DECODE");
  });

  it("end() accepts an empty fragment", () => {
    expect(() => new DbnDecoder({ skipMetadata: true }).end()).not.toThrow();
  });

  it("end() throws on a truncated zstd frame", () => {
    const compressed = zstdCompressSync(MBO_V3);
    const dec = new DbnDecoder();
    dec.write(compressed.subarray(0, compressed.length - 4));
    expect(catchError(() => dec.end()).code).toBe("ERR_DBN_IO");
  });

  it("write() after end() throws without keeping the error", () => {
    const dec = new DbnDecoder({ skipMetadata: true });
    dec.end();
    expect(catchError(() => dec.write(MBO_V3_RECORDS)).code).toBe("ERR_DBN_BAD_ARGUMENT");
    // The input was complete, so ending again still succeeds
    expect(() => dec.end()).not.toThrow();
  });

  it.each<[string, unknown]>([
    ["upgradePolicy upgradeToV2", { upgradePolicy: "upgradeToV2" }],
    ["upgradePolicy upgradeToV4", { upgradePolicy: "upgradeToV4" }],
    ["inputVersion 4", { skipMetadata: true, inputVersion: 4 }],
    ["inputVersion 9", { skipMetadata: true, inputVersion: 9 }],
  ])("rejects %s", (_, options) => {
    // @ts-expect-error testing invalid input from untyped callers
    const err = catchError(() => new DbnDecoder(options));
    expect(err.code).toBe("ERR_DBN_BAD_ARGUMENT");
  });

  it("accepts undefined options and fields", () => {
    expect(() => new DbnDecoder(undefined)).not.toThrow();
    expect(
      () =>
        new DbnDecoder({
          upgradePolicy: undefined,
          tsOut: undefined,
          inputVersion: undefined,
          skipMetadata: undefined,
        }),
    ).not.toThrow();
  });
});

// A decoder frees its native state once it's done, so these check that every call
// afterwards behaves as before.
describe("DbnDecoder after it's done", () => {
  it("throws the same error on every call after end() threw", () => {
    const dec = new DbnDecoder();
    dec.write(MBO_V3.subarray(0, MBO_V3.length - 1));
    const err = catchError(() => dec.end());
    expect(err.code).toBe("ERR_DBN_DECODE");
    expect(catchError(() => dec.write(MBO_V3_RECORDS)).message).toBe(err.message);
    expect(catchError(() => dec.end()).message).toBe(err.message);
  });

  it.each([
    ["uncompressed", MBO_V3],
    ["zstd", zstdCompressSync(MBO_V3)],
  ])("rejects writes but ends again after a %s stream ended", (_, input) => {
    const dec = new DbnDecoder();
    expect(decodeChunks(dec, [input]).records.equals(MBO_V3_RECORDS)).toBe(true);
    const err = catchError(() => dec.write(MBO_V3_RECORDS));
    expect(err.code).toBe("ERR_DBN_BAD_ARGUMENT");
    expect(err.message).toBe("write() called after end()");
    expect(() => dec.end()).not.toThrow();
  });

  it("throws a zstd error on every call after it's found", () => {
    const valid = zstdCompressSync(MBO_V3);
    const corrupt = Buffer.concat([valid.subarray(0, 4), Buffer.alloc(32, 0xff)]);
    const dec = new DbnDecoder();
    expect(dec.write(Buffer.concat([valid, corrupt])).count).toBe(2);
    const err = catchError(() => dec.write(valid));
    expect(err.code).toBe("ERR_DBN_IO");
    for (const call of [() => dec.end(), () => dec.write(valid)]) {
      expect(catchError(call)).toMatchObject({ code: err.code, message: err.message });
    }
  });

  it("keeps the records returned with an error valid", () => {
    const dec = new DbnDecoder({ skipMetadata: true });
    const out = dec.write(Buffer.concat([MBO_V3_RECORDS, Buffer.alloc(16)]));
    const copy = Buffer.from(out.records);
    expect(catchError(() => dec.write(MBO_V3_RECORDS)).code).toBe("ERR_DBN_DECODE");
    catchError(() => dec.end());
    expect(out.records.equals(copy)).toBe(true);
    expect(out.records.equals(MBO_V3_RECORDS)).toBe(true);
  });

  it("keeps the records returned before end() valid", () => {
    const dec = new DbnDecoder();
    const { records } = dec.write(MBO_V3);
    const copy = Buffer.from(records);
    dec.end();
    expect(records.equals(copy)).toBe(true);
  });
});

describe("DbnDecoder close()", () => {
  it("rejects write() and end() afterwards without keeping the error", () => {
    const dec = new DbnDecoder();
    dec.write(MBO_V3.subarray(0, 100));
    dec.close();
    for (const [call, name] of [
      [() => dec.write(MBO_V3_RECORDS), "write"],
      [() => dec.end(), "end"],
      [() => dec.write(MBO_V3_RECORDS), "write"],
    ] as const) {
      const err = catchError(call);
      expect(err.code).toBe("ERR_DBN_BAD_ARGUMENT");
      expect(err.message).toBe(`${name}() called after close()`);
    }
  });

  it("doesn't check that the input is complete", () => {
    for (const input of [MBO_V3.subarray(0, 20), MBO_V3.subarray(0, MBO_V3.length - 1)]) {
      const dec = new DbnDecoder();
      dec.write(input);
      expect(() => dec.close()).not.toThrow();
    }
  });

  it("is idempotent", () => {
    const dec = new DbnDecoder();
    dec.close();
    expect(() => dec.close()).not.toThrow();
    expect(catchError(() => dec.end()).message).toBe("end() called after close()");
  });

  it("comes after end() and before a kept error", () => {
    const ended = new DbnDecoder();
    ended.write(MBO_V3);
    ended.end();
    ended.close();
    expect(catchError(() => ended.write(MBO_V3)).message).toBe("write() called after close()");

    const failed = new DbnDecoder({ skipMetadata: true });
    failed.write(Buffer.concat([MBO_V3_RECORDS, Buffer.alloc(16)]));
    failed.close();
    const err = catchError(() => failed.write(MBO_V3_RECORDS));
    expect(err.code).toBe("ERR_DBN_DECODE");
    expect(catchError(() => failed.end())).toMatchObject({ code: err.code, message: err.message });
  });

  it("keeps the records returned before it valid", () => {
    const dec = new DbnDecoder({ skipMetadata: true });
    const { records } = dec.write(MBO_V3_RECORDS);
    dec.close();
    expect(records.equals(MBO_V3_RECORDS)).toBe(true);
  });
});
