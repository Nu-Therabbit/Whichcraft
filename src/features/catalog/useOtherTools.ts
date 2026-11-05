import { useReducer } from "react";
import { useAppServices } from "../../composition/AppServicesContext";
import { useWriteCoordinator } from "../../coordination/WriteCoordinatorContext";
import type { ManagedInstallation } from "./types";

type Notice = { kind: "removed" | "incomplete" } | { kind: "error"; message: string };
type State = { review: ManagedInstallation | null; busy: boolean; notice: Notice | null };
type Intent =
  | { type: "review"; installation: ManagedInstallation }
  | { type: "close" }
  | { type: "remove" }
  | { type: "openFolder"; root: string };
type Event =
  | Exclude<Intent, { type: "remove" | "openFolder" }>
  | { type: "removing" }
  | { type: "removed" }
  | { type: "removeFailed"; notice: Notice }
  | { type: "openFailed"; message: string };

function reduce(state: State, event: Event): State {
  switch (event.type) {
    case "review":
      return { review: event.installation, busy: false, notice: null };
    case "close":
      return state.busy ? state : { review: null, busy: false, notice: null };
    case "removing":
      return { ...state, busy: true, notice: null };
    case "removed":
      return { review: null, busy: false, notice: { kind: "removed" } };
    case "removeFailed":
      return { ...state, busy: false, notice: event.notice };
    case "openFailed":
      return { ...state, notice: { kind: "error", message: event.message } };
  }
}

export function useOtherTools(reload: () => void) {
  const { tools, platform } = useAppServices();
  const coordination = useWriteCoordinator();
  const [state, dispatch] = useReducer(reduce, { review: null, busy: false, notice: null });

  async function remove() {
    if (!state.review || state.busy) return;
    const admission = coordination.tryBeginToolsWrite("uninstall");
    if (!admission.ok) {
      dispatch({ type: "removeFailed", notice: { kind: "error", message: admission.reason } });
      return;
    }
    dispatch({ type: "removing" });
    let success = false;
    try {
      const outcome = await tools.uninstallCatalog(state.review);
      if (outcome.status === "removed") {
        success = true;
        dispatch({ type: "removed" });
        reload();
      } else {
        dispatch({
          type: "removeFailed",
          notice:
            outcome.status === "blocked"
              ? { kind: "error", message: outcome.reason }
              : { kind: "incomplete" },
        });
      }
    } catch (error) {
      dispatch({ type: "removeFailed", notice: { kind: "error", message: String(error) } });
    } finally {
      coordination.endToolsWrite(admission.admission, success ? "success" : "failure");
    }
  }

  const send = (intent: Intent) => {
    if (intent.type === "remove") void remove();
    else if (intent.type === "openFolder")
      void platform.openFolder(intent.root).catch((error) => {
        dispatch({ type: "openFailed", message: String(error) });
      });
    else dispatch(intent);
  };
  return { state, send };
}
