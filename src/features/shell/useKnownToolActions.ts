import { useReducer } from "react";
import { useAppServices } from "../../composition/AppServicesContext";
import type { KnownTool } from "../tools/types";

type Notice = { kind: "copied"; name: string } | { kind: "error"; message: string };
type Intent = { type: "openFolder"; tool: KnownTool } | { type: "copyPath"; tool: KnownTool };
type Event = { type: "started" } | { type: "copied"; name: string } | { type: "failed"; message: string };

function reduce(_: Notice | null, event: Event): Notice | null {
  switch (event.type) {
    case "started":
      return null;
    case "copied":
      return { kind: "copied", name: event.name };
    case "failed":
      return { kind: "error", message: event.message };
  }
}

/** The two things a known tool's row can do, and what the last one led to. */
export function useKnownToolActions() {
  const { platform } = useAppServices();
  const [notice, dispatch] = useReducer(reduce, null);

  const send = async ({ type, tool }: Intent) => {
    dispatch({ type: "started" });
    try {
      if (type === "openFolder") {
        await platform.openFolder(tool.effective.directory);
      } else {
        await navigator.clipboard.writeText(tool.effective.path);
        dispatch({ type: "copied", name: tool.name });
      }
    } catch (err) {
      dispatch({ type: "failed", message: String(err) });
    }
  };
  return { notice, send };
}
