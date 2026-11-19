import { describe, expect, it } from "vitest";
import { readShellNavigation, shellNavigationHref } from "./shellNavigation";

describe("shell navigation", () => {
  it("opens the matching Git & SSH tab for the old configuration URLs", () => {
    expect(readShellNavigation("?page=git-config")).toMatchObject({ page: "git-ssh", configurationTab: "git" });
    expect(readShellNavigation("?page=ssh")).toMatchObject({ page: "git-ssh", configurationTab: "ssh" });
  });

  it("reads tab=git|ssh on the merged page and defaults to git", () => {
    expect(readShellNavigation("?page=git-ssh&tab=ssh")).toMatchObject({ page: "git-ssh", configurationTab: "ssh" });
    expect(readShellNavigation("?page=git-ssh&tab=git").configurationTab).toBe("git");
    expect(readShellNavigation("?page=git-ssh").configurationTab).toBe("git");
    expect(readShellNavigation("?page=git-ssh&tab=nonsense").configurationTab).toBe("git");
  });

  it("redirects install=1 to Catalog and keeps the tool only on the catalog page", () => {
    expect(readShellNavigation("?install=1").page).toBe("catalog");
    expect(readShellNavigation("?page=catalog&tool=bun").catalogTool).toBe("bun");
    expect(readShellNavigation("?page=tools&tool=bun").catalogTool).toBeNull();
  });

  it("rewrites an old URL to the canonical one", () => {
    const href = shellNavigationHref({}, "http://localhost/?page=ssh");
    expect(href).toBe("/?page=git-ssh&tab=ssh");
    expect(shellNavigationHref({}, "http://localhost/?install=1")).toBe("/?page=catalog");
  });
});
