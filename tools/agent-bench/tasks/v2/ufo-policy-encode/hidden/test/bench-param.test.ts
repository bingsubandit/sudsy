import { describe, expect, test } from "vitest";
import { withParam } from "../src";

describe("withParam", () => {
  test("replaces and keeps", () => {
    expect(withParam("/a?x=1&y=2", "x", "3")).toBe("/a?x=3&y=2");
    expect(withParam("/a", "q", "a b&c")).toBe("/a?q=a+b%26c");
  });
});
