/** Desktop shell page and Environment tab routing via URL search params. */

export type ShellPage = "tools" | "catalog" | "environment" | "settings" | "profiles" | "git-ssh";
export type ShellConfigurationTab = "git" | "ssh";

export type ShellEnvironmentTab = "variables" | "snapshots" | "import-export" | "check-command";

const PAGE_VALUES: ShellPage[] = ["tools", "catalog", "environment", "settings", "profiles", "git-ssh"];
const ENV_TAB_VALUES: ShellEnvironmentTab[] = [
  "variables",
  "snapshots",
  "import-export",
  "check-command",
];

function parsePage(value: string | null): ShellPage {
  if (value && PAGE_VALUES.includes(value as ShellPage)) return value as ShellPage;
  return "tools";
}

function parseEnvTab(value: string | null): ShellEnvironmentTab {
  if (value && ENV_TAB_VALUES.includes(value as ShellEnvironmentTab)) {
    return value as ShellEnvironmentTab;
  }
  return "variables";
}

export type ShellNavigation = {
  page: ShellPage;
  envTab: ShellEnvironmentTab;
  configurationTab: ShellConfigurationTab;
  catalogTool: string | null;
};

export function readShellNavigation(search = window.location.search): ShellNavigation {
  const params = new URLSearchParams(search);
  const page = params.get("page");
  const legacyConfiguration = page === "git-config" || page === "ssh";
  return {
    page: legacyConfiguration ? "git-ssh" : params.get("install") === "1" ? "catalog" : parsePage(page),
    envTab: parseEnvTab(params.get("env")),
    configurationTab: page === "ssh" || (page === "git-ssh" && params.get("tab") === "ssh") ? "ssh" : "git",
    catalogTool: page === "catalog" ? params.get("tool") : null,
  };
}

export function shellNavigationHref(
  patch: Partial<ShellNavigation>,
  baseHref = window.location.href,
): string {
  const url = new URL(baseHref);
  const current = readShellNavigation(url.search);
  const next = { ...current, ...patch };
  url.searchParams.delete("presentation");
  if (next.page === "tools") url.searchParams.delete("page");
  else url.searchParams.set("page", next.page);
  if (next.page === "environment") url.searchParams.set("env", next.envTab);
  else url.searchParams.delete("env");
  if (next.page === "git-ssh") url.searchParams.set("tab", next.configurationTab);
  else url.searchParams.delete("tab");
  url.searchParams.delete("install");
  if (next.page === "catalog" && next.catalogTool) url.searchParams.set("tool", next.catalogTool);
  else url.searchParams.delete("tool");
  return `${url.pathname}${url.search}${url.hash}`;
}
