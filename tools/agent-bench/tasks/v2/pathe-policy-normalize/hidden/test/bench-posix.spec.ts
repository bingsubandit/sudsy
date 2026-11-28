import { describe, expect, it } from "vitest";
import { toPosix } from "../src/utils";

describe("toPosix", () => {
  it("converts separators and the drive letter", () => {
    expect(toPosix("c:\\a\\b")).toBe("C:/a/b");
    expect(toPosix("a/b")).toBe("a/b");
  });
});
