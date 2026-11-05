import { useCallback, useEffect, useState } from "react";
import {
  readShellNavigation,
  shellNavigationHref,
  type ShellConfigurationTab,
  type ShellEnvironmentTab,
  type ShellNavigation,
  type ShellPage,
} from "../../lib/shellNavigation";

export function useShellNavigation() {
  const [nav, setNav] = useState<ShellNavigation>(() => readShellNavigation());

  useEffect(() => {
    const onPop = () => {
      const next = readShellNavigation();
      const params = new URLSearchParams(window.location.search);
      const page = params.get("page");
      if (page === "git-config" || page === "ssh" || params.get("install") === "1")
        window.history.replaceState(window.history.state, "", shellNavigationHref(next));
      setNav(next);
    };
    onPop();
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);

  const navigate = useCallback((patch: Partial<ShellNavigation>) => {
    const href = shellNavigationHref(patch);
    window.history.pushState(null, "", href);
    setNav(readShellNavigation());
  }, []);

  const goPage = useCallback((page: ShellPage) => navigate({ page, catalogTool: null }), [navigate]);
  const goEnvTab = useCallback(
    (envTab: ShellEnvironmentTab) => navigate({ page: "environment", envTab }),
    [navigate],
  );
  const goConfigurationTab = useCallback(
    (configurationTab: ShellConfigurationTab) => navigate({ page: "git-ssh", configurationTab }),
    [navigate],
  );
  const openCatalogTool = useCallback((catalogTool: string) => {
    const current = readShellNavigation();
    window.history.pushState({ catalogFromBrowse: current.page === "catalog" && !current.catalogTool }, "",
      shellNavigationHref({ page: "catalog", catalogTool }));
    setNav(readShellNavigation());
  }, []);
  const backToCatalog = useCallback(() => {
    if (window.history.state?.catalogFromBrowse) {
      window.history.back();
      return;
    }
    window.history.replaceState(null, "", shellNavigationHref({ page: "catalog", catalogTool: null }));
    setNav(readShellNavigation());
  }, []);

  return { ...nav, goPage, goEnvTab, goConfigurationTab, openCatalogTool, backToCatalog };
}
