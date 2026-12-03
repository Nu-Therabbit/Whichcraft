import { type RefObject, useEffect, useRef } from "react";
import { Button } from "../../components/ui/Button";
import { TextInput } from "../../components/ui/TextInput";
import { useI18n } from "../../hooks/useI18n";
import type { AddSshHostIntent, ConfigurationPlan } from "./api";
import { useConfiguration } from "./useConfiguration";

const SERVICES = [
  { label: "GitHub", host: "github.com", user: "git" },
  { label: "GitLab", host: "gitlab.com", user: "git" },
  { label: "Bitbucket", host: "bitbucket.org", user: "git" },
];

interface QuickFillOption {
  label: string;
  host: string;
  user: string;
  port: string;
}

function QuickFill({ draft }: { draft: AddSshHostIntent }) {
  const { t } = useI18n();
  const { state, dispatch } = useConfiguration();
  const ssh = state.view?.ssh;
  if (!ssh) return null;
  const remotes = ssh.remoteSuggestions.map((s) => ({
    label: t("configuration.fill_remote_option", { host: s.host, remotes: s.remotes.join(", ") }),
    host: s.host,
    user: s.user ?? "",
    port: s.port?.toString() ?? "",
  }));
  const services = SERVICES.filter((s) => !remotes.some((r) => r.host === s.host)).map((s) => ({
    ...s,
    port: "",
  }));
  const row = (title: string, options: QuickFillOption[]) =>
    options.length > 0 && (
      <fieldset className="flex flex-col gap-1 min-w-0">
        <legend className="text-xs text-muted mb-1">{title}</legend>
        <div className="flex gap-2 flex-wrap">
          {options.map((option) => {
            const taken = ssh.addHost.configuredHosts.includes(option.host);
            return (
              <Button
                key={option.host}
                variant="secondary"
                className="accent-selection config-fill"
                aria-pressed={!taken && draft.host === option.host}
                disabled={taken || state.writing}
                onClick={() =>
                  dispatch({
                    type: "edit",
                    draft: {
                      ...draft,
                      host: option.host,
                      hostName: "",
                      user: option.user,
                      port: option.port,
                    },
                  })
                }
              >
                {taken
                  ? t("configuration.already_configured", { label: option.label })
                  : option.label}
              </Button>
            );
          })}
        </div>
      </fieldset>
    );
  return (
    <>
      {row(t("configuration.fill_remotes"), remotes)}
      {row(t("configuration.fill_services"), services)}
    </>
  );
}

export function AddHostForm({
  draft,
  formRef,
  onCancel,
}: {
  draft: AddSshHostIntent;
  formRef: RefObject<HTMLFormElement | null>;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  const { state, dispatch } = useConfiguration();
  const failed = hostFieldError(state.error);
  const error = (field: string) => (failed?.field === field ? failed.message : undefined);
  const update = (patch: Partial<AddSshHostIntent>) =>
    dispatch({ type: "edit", draft: { ...draft, ...patch } });
  const keys = state.view?.ssh.keys.filter((k) => k.exists).map((k) => k.path) ?? [];
  if (draft.identityFile && !keys.includes(draft.identityFile)) keys.push(draft.identityFile);
  const field = (name: "host" | "hostName" | "user" | "port", hint?: string) => (
    <div className="flex flex-col gap-1">
      <TextInput
        id={`add-host-${name}`}
        label={t(`configuration.field_${name}`)}
        value={draft[name]}
        error={error(name)}
        aria-invalid={error(name) !== undefined}
        aria-describedby={hint ? `add-host-${name}-hint` : undefined}
        disabled={state.writing}
        autoComplete="off"
        spellCheck={false}
        inputMode={name === "port" ? "numeric" : undefined}
        onChange={(e) => update({ [name]: e.target.value })}
      />
      {hint && (
        <p id={`add-host-${name}-hint`} className="text-xs text-muted">
          {hint}
        </p>
      )}
    </div>
  );
  return (
    <form
      ref={formRef}
      onSubmit={(e) => {
        e.preventDefault();
        dispatch({ type: "preview" });
      }}
      className="flex flex-col gap-3 min-w-0"
    >
      <p className="text-xs text-muted wrap-anywhere">
        {t("configuration.add_host_target", { path: state.view?.ssh.addHost.path ?? "" })}
      </p>
      <QuickFill draft={draft} />
      {field("host", t("configuration.hint_host"))}
      {field("hostName", t("configuration.hint_hostName"))}
      {field("user", t("configuration.hint_optional"))}
      {field("port", t("configuration.hint_optional"))}
      <div className="flex flex-col gap-1 min-w-0">
        <label htmlFor="add-host-identity" className="text-sm font-medium text-muted">
          {t("configuration.field_identityFile")}
        </label>
        <div className="flex flex-wrap gap-2">
          <select
            id="add-host-identity"
            className="config-select flex-1 min-w-48"
            value={draft.identityFile}
            aria-invalid={error("identityFile") !== undefined}
            aria-describedby={error("identityFile") ? "add-host-identity-error" : undefined}
            disabled={state.writing}
            onChange={(e) => update({ identityFile: e.target.value })}
          >
            <option value="">{t("configuration.choose_key")}</option>
            {keys.map((path) => (
              <option key={path} value={path}>
                {path}
              </option>
            ))}
          </select>
          <Button
            variant="secondary"
            disabled={state.writing}
            onClick={() => dispatch({ type: "chooseIdentityFile" })}
          >
            {t("configuration.choose_key_file")}
          </Button>
        </div>
        {draft.identityFile && (
          <p className="text-xs text-muted wrap-anywhere" translate="no">
            {draft.identityFile}
          </p>
        )}
        {error("identityFile") && (
          <p id="add-host-identity-error" className="text-sm text-danger" role="alert">
            {error("identityFile")}
          </p>
        )}
        <p className="text-xs text-muted">{t("configuration.hint_identity")}</p>
      </div>
      <label className="flex items-start gap-2 text-sm">
        <input
          type="checkbox"
          className="mt-1"
          checked={draft.identitiesOnly}
          disabled={state.writing}
          onChange={(e) => update({ identitiesOnly: e.target.checked })}
        />
        <span>{t("configuration.field_identitiesOnly")}</span>
      </label>
      <div className="flex gap-2">
        <Button type="submit" variant="primary" disabled={state.loading || state.writing}>
          {t("configuration.preview")}
        </Button>
        <Button
          variant="secondary"
          disabled={state.writing}
          onClick={onCancel}
        >
          {t("configuration.cancel")}
        </Button>
      </div>
    </form>
  );
}

/** The file as it would be written, numbered, with the added lines marked. */
export function AddedLines({ plan }: { plan: ConfigurationPlan }) {
  const { t } = useI18n();
  const added = plan.addedLines;
  const first = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (added) first.current?.scrollIntoView?.({ block: "nearest" });
  }, [added]);
  if (!added) return null;
  const lines = plan.after.replace(/^﻿/, "").split(/\r?\n/);
  if (lines[lines.length - 1] === "") lines.pop();
  return (
    <div className="flex flex-col gap-2 min-w-0">
      <h3>{t("configuration.added_lines", { first: added.first, last: added.last })}</h3>
      <div className="config-source config-numbered" translate="no">
        {lines.map((text, index) => {
          const number = index + 1;
          const isAdded = number >= added.first && number <= added.last;
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a line is identified by its number.
            <div key={index} ref={number === added.first ? first : undefined}>
              <span aria-hidden="true">
                {number} {isAdded ? "+" : " "}
              </span>
              {isAdded ? <ins>{text}</ins> : <span>{text}</span>}
            </div>
          );
        })}
      </div>
    </div>
  );
}

/** The backend names the field a rule belongs to as `[field] message`. */
export function hostFieldError(error: string | null) {
  const found = /^(?:Error: )?Invalid input: \[(host|hostName|user|port|identityFile)\] ([\s\S]*)$/.exec(
    error ?? "",
  );
  return found ? { field: found[1], message: found[2] } : null;
}
