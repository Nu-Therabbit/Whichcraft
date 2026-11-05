import { useEffect, useRef } from "react";
import { Button } from "../../components/ui/Button";
import { Modal } from "../../components/ui/Modal";
import { useI18n } from "../../hooks/useI18n";
import type { ManagedInstallation } from "./types";
import type { CatalogRead } from "./useCatalog";
import { useOtherTools } from "./useOtherTools";

export function OtherTools({
  inventory,
  target,
  onFocusTarget,
  reload,
}: {
  inventory: CatalogRead<ManagedInstallation[]>;
  target: string | null;
  onFocusTarget: () => void;
  reload: () => void;
}) {
  const { t } = useI18n();
  const {
    state: { review, busy, notice },
    send,
  } = useOtherTools(reload);
  const message =
    notice?.kind === "error"
      ? notice.message
      : notice?.kind === "incomplete"
        ? t("catalog.uninstall_incomplete")
        : notice?.kind === "removed"
          ? t("catalog.removed")
          : null;
  const result = useRef<HTMLParagraphElement>(null);

  useEffect(() => {
    if (!target || inventory.status !== "ready") return;
    const row = Array.from(document.querySelectorAll<HTMLElement>("[data-managed-root]")).find(
      (item) => item.dataset.managedRoot === target,
    );
    if (row) {
      row.scrollIntoView?.({ block: "nearest" });
      row.focus();
      onFocusTarget();
    }
  }, [target, inventory, onFocusTarget]);

  useEffect(() => {
    if (!review && notice?.kind === "removed") result.current?.focus();
  }, [review, notice]);

  return (
    <section className="mt-5 space-y-2" aria-labelledby="other-tools-heading">
      <h2 id="other-tools-heading" className="shell-section-title">
        {t("catalog.other_tools")}
      </h2>
      {!review && notice && (
        <p
          ref={result}
          tabIndex={-1}
          role={notice.kind === "removed" ? "status" : "alert"}
          className={notice.kind === "removed" ? "text-success" : "text-danger"}
        >
          {message}
        </p>
      )}
      {inventory.status === "loading" && <p className="text-sm text-muted">{t("app.loading")}</p>}
      {inventory.status === "unavailable" && (
        <p className="text-sm text-muted">{t("catalog.other_engine_required")}</p>
      )}
      {inventory.status === "error" && (
        <div className="space-y-2">
          <p role="alert" className="text-danger wrap-anywhere">
            {inventory.message}
          </p>
          <Button variant="secondary" size="sm" onClick={reload}>
            {t("catalog.retry")}
          </Button>
        </div>
      )}
      {inventory.status === "ready" &&
        (inventory.value.length === 0 ? (
          <p className="text-sm text-muted">{t("catalog.other_empty")}</p>
        ) : (
          <ul className="shell-panel">
            {inventory.value.map((installation) => (
              <li
                key={installation.root}
                tabIndex={-1}
                data-managed-root={installation.root}
                className="shell-panel-row flex flex-wrap items-center gap-2 px-3 py-2 focus:ring-2 focus:ring-inset focus:ring-accent"
              >
                <div className="min-w-0 flex-1">
                  <p className="font-medium" translate="no">
                    {installation.toolRef.backend.split(/[:/]/).pop()} · {installation.version}
                  </p>
                  <p className="text-xs text-muted wrap-anywhere" translate="no">
                    {installation.toolRef.backend} · {installation.store}
                  </p>
                </div>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => send({ type: "openFolder", root: installation.root })}
                >
                  {t("tools.uninstall.open_folder")}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => send({ type: "review", installation })}
                >
                  {t("tools.uninstall_button")}
                </Button>
              </li>
            ))}
          </ul>
        ))}
      <Modal
        open={review !== null}
        title={t("catalog.review_uninstall")}
        size="md"
        onClose={() => send({ type: "close" })}
      >
        {review && (
          <div className="p-4 space-y-3">
            <p className="font-medium" translate="no">
              {review.toolRef.backend} · {review.version}
            </p>
            <p className="text-sm text-muted wrap-anywhere" translate="no">
              {review.root}
            </p>
            {notice && (
              <p role="alert" className="text-danger wrap-anywhere">
                {message}
              </p>
            )}
            <Button variant="danger" disabled={busy} onClick={() => send({ type: "remove" })}>
              {t(busy ? "catalog.removing" : "tools.uninstall_button")}
            </Button>
          </div>
        )}
      </Modal>
    </section>
  );
}
