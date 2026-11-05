import { useEffect, useReducer } from "react";
import { useAppServices } from "../../composition/AppServicesContext";
import { useWriteCoordinator } from "../../coordination/WriteCoordinatorContext";
import { installStoreGate } from "../shell/installStoreGate";
import { useTools } from "../tools/ToolsContext";
import type { CatalogInstallFailure, CatalogTool, CatalogVersion } from "./types";

type Size = { downloadBytes: number | null; diskBytes: number | null };
type Failure = { reason: CatalogInstallFailure; message: string };

interface PickerState {
  distribution: string | null;
  revision: number;
  rows: CatalogVersion[] | null;
  loadError: string | null;
  filter: string;
  chosen: CatalogVersion | null;
  size: Size | null;
  busy: boolean;
  failure: Failure | null;
}

type Intent =
  | { type: "chooseDistribution"; distribution: string }
  | { type: "chooseRelease"; release: CatalogVersion }
  | { type: "filter"; filter: string }
  | { type: "retry" }
  | { type: "install" };

type Event =
  | Exclude<Intent, { type: "install" }>
  | { type: "loading" }
  | { type: "loaded"; revision: number; rows: CatalogVersion[] }
  | { type: "loadFailed"; revision: number; message: string }
  | { type: "sized"; release: CatalogVersion; size: Size }
  | { type: "installStarted" }
  | { type: "installBlocked"; message: string }
  | { type: "installFailed"; failure: Failure }
  | { type: "installed"; token: string; root: string };

function reduce(state: PickerState, event: Event): PickerState {
  switch (event.type) {
    case "chooseDistribution":
      return {
        ...state,
        distribution: event.distribution,
        revision: state.revision + 1,
        chosen: null,
        rows: null,
        loadError: null,
        size: null,
        failure: null,
      };
    case "chooseRelease":
      return { ...state, chosen: event.release, size: null, failure: null };
    case "filter":
      return { ...state, filter: event.filter };
    case "retry":
      return { ...state, revision: state.revision + 1 };
    case "loading":
      return { ...state, rows: null, size: null, loadError: null };
    case "loaded":
      if (event.revision !== state.revision) return state;
      return {
        ...state,
        rows: event.rows,
        chosen: event.rows.find((row) => row.token === state.chosen?.token) ?? null,
      };
    case "loadFailed":
      return event.revision === state.revision ? { ...state, loadError: event.message } : state;
    case "sized":
      return state.chosen === event.release ? { ...state, size: event.size } : state;
    case "installStarted":
      return { ...state, busy: true, failure: null };
    case "installBlocked":
      return state.busy
        ? state
        : { ...state, failure: { reason: "other", message: event.message } };
    case "installFailed":
      return { ...state, busy: false, failure: event.failure };
    case "installed": {
      const rows =
        state.rows?.map((row) =>
          row.token === event.token ? { ...row, installedRoot: event.root } : row,
        ) ?? null;
      return {
        ...state,
        rows,
        busy: false,
        chosen: rows?.find((row) => row.token === event.token) ?? null,
      };
    }
  }
}

const PRERELEASE = /(?:nightly|preview|alpha|beta|canary|[.-]rc\d*|\d(?:a|b|rc)\d+(?:$|[+._-]))/i;

export interface VersionPickerEvents {
  onInstalled?: (root: string) => void;
  onLatest: (short: string, latest: string | null) => void;
  onBusy?: (busy: boolean) => void;
  onUnavailable: (short: string, token: string) => void;
}

export function useVersionPicker(
  tool: CatalogTool,
  { onInstalled, onLatest, onBusy, onUnavailable }: VersionPickerEvents,
) {
  const { tools } = useAppServices();
  const coordination = useWriteCoordinator();
  const { state: toolsState, dispatch: toolsDispatch } = useTools();
  const [state, dispatch] = useReducer(
    reduce,
    tool.toolRef?.distribution ?? null,
    (distribution) => ({
      distribution,
      revision: 0,
      rows: null,
      loadError: null,
      filter: "",
      chosen: null,
      size: null,
      busy: false,
      failure: null,
    }),
  );
  const { distribution, chosen, busy, revision, rows } = state;
  const gate = installStoreGate(toolsState.settings, toolsDispatch);
  const store = gate.installStore;

  useEffect(() => {
    if (!tool.toolRef || !store) return;
    let current = true;
    dispatch({ type: "loading" });
    void tools.catalogVersions(tool.short, distribution).then(
      (result) => {
        if (!current) return;
        dispatch({ type: "loaded", revision, rows: [...result].reverse() });
      },
      (error) => {
        if (current) dispatch({ type: "loadFailed", revision, message: String(error) });
      },
    );
    return () => {
      current = false;
    };
  }, [tools, tool, distribution, revision, store]);

  useEffect(() => {
    if (rows)
      onLatest(tool.short, rows.find(({ version }) => !PRERELEASE.test(version))?.version ?? null);
  }, [rows, tool.short, onLatest]);

  useEffect(() => {
    if (!chosen || chosen.installedRoot) return;
    let current = true;
    void tools.catalogSize(tool.short, distribution, chosen.token).then(
      (size) => {
        if (current) dispatch({ type: "sized", release: chosen, size });
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [tools, tool.short, distribution, chosen]);

  async function install() {
    if (!chosen || busy || !gate.confirmed) return;
    const admission = coordination.tryBeginToolsWrite("install");
    if (!admission.ok) {
      dispatch({ type: "installBlocked", message: admission.reason });
      return;
    }
    dispatch({ type: "installStarted" });
    onBusy?.(true);
    let success = false;
    try {
      const result = await tools.installCatalog({
        short: tool.short,
        distribution,
        version: chosen.token,
        store,
      });
      if (result.status === "failed") {
        if (result.reason === "windows") onUnavailable(tool.short, chosen.token);
        dispatch({ type: "installFailed", failure: result });
        return;
      }
      success = true;
      dispatch({ type: "installed", token: chosen.token, root: result.root });
      onInstalled?.(result.root);
    } catch (error) {
      dispatch({ type: "installFailed", failure: { reason: "other", message: String(error) } });
    } finally {
      onBusy?.(false);
      coordination.endToolsWrite(admission.admission, success ? "success" : "failure");
    }
  }

  const send = (intent: Intent) => {
    if (intent.type === "install") void install();
    else dispatch(intent);
  };
  return {
    state,
    gate,
    send,
    store,
    settings: toolsState.settings,
    savingSettings: toolsState.savingSettings,
    settingsError: toolsState.error,
  };
}
