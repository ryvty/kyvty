import { test } from "node:test";
import assert from "node:assert/strict";
import { ago, bytes, clock, compact, duration, fuzzy, monogram, versionCompare } from "./format.ts";

test("bytes", () => {
  assert.equal(bytes(0), "0 B");
  assert.equal(bytes(1536), "1.5 KB");
  assert.equal(bytes(250 * 1024 * 1024), "250 MB");
});

test("compact", () => {
  assert.equal(compact(999), "999");
  assert.equal(compact(1234), "1.2k");
  assert.equal(compact(45_600_000), "46M");
});

test("time", () => {
  assert.equal(ago(1000, 1030), "now");
  assert.equal(ago(1000, 1000 + 7200), "2h");
  assert.equal(ago(null), "—");
  assert.equal(duration(3 * 3600 + 5 * 60), "3h 05m");
  assert.equal(clock(62), "1:02");
  assert.equal(clock(3725), "1:02:05");
});

test("monogram", () => {
  assert.equal(monogram("Survival Pack"), "SP");
  assert.equal(monogram("1.21.4"), "1.21");
  assert.equal(monogram("create"), "CR");
});

test("fuzzy", () => {
  assert.ok(fuzzy("sod", "Sodium") > fuzzy("sdm", "Sodium"));
  assert.equal(fuzzy("xyz", "Sodium"), 0);
  assert.ok(fuzzy("1.21 fab", "Create 1.21 Fabric") > 0);
});

test("versions", () => {
  assert.ok(versionCompare("1.21.10", "1.21.9") > 0);
  assert.ok(versionCompare("1.8.9", "1.12.2") < 0);
  assert.equal(versionCompare("1.20", "1.20"), 0);
});
