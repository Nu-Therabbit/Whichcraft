import type { ToolKind } from "../tools/types";

export interface ManagedToolRef {
  backend: string;
  distribution: string | null;
}

export type CatalogUnavailable =
  | "otherToolchain"
  | "unpinnedPlugin"
  | "unverifiedSource"
  | "windows";

export interface CatalogTool {
  short: string;
  backends: string[];
  description: string;
  aliases: string[];
  integrated: ToolKind | null;
  toolRef: ManagedToolRef | null;
  distributions: string[];
  unavailable: CatalogUnavailable | null;
}

export interface CatalogVersion {
  version: string;
  token: string;
  installedRoot: string | null;
}

export interface ManagedInstallation {
  toolRef: ManagedToolRef;
  version: string;
  root: string;
  store: string;
}

export type CatalogInstallFailure = "windows" | "checksum" | "network" | "other";
export interface CatalogInstallRequest {
  short: string;
  distribution: string | null;
  version: string;
  store: string;
}
export type CatalogInstallResult =
  | { status: "installed" | "alreadyInstalled"; root: string }
  | { status: "failed"; reason: CatalogInstallFailure; message: string };
