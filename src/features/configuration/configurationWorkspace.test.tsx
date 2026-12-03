import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { AppServicesProvider } from "../../composition/AppServicesContext";
import { splitWhichcraftApi } from "../../composition/appServices";
import { WriteCoordinatorProvider } from "../../coordination/WriteCoordinatorContext";
import { fakeApi } from "../../test/toolsTestHarness";
import { ConfigurationProvider } from "./useConfiguration";
import { ConfigurationWorkspace } from "./ConfigurationWorkspace";
import { configurationFixture, fakeConfigurationApi } from "../../test/fakeConfigurationApi";
import { createWriteCoordinator } from "../../coordination/createWriteCoordinator";
import { ConfigurationOperationBanner } from "./ConfigurationWorkspace";
import { WRITE_BUSY_MESSAGE } from "../../coordination/types";
import { DesktopShellApp } from "../shell/DesktopShellApp";
import { UndoProvider } from "../../contexts/UndoContext";
import { inst } from "../../test/toolsTestHarness";

beforeEach(() => window.history.replaceState(null, "", "/"));
function renderSsh(api: ReturnType<typeof fakeConfigurationApi>, platform = {}) {
  return render(
    <AppServicesProvider services={splitWhichcraftApi(fakeApi({ ...api, ...platform }))}>
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationWorkspace page="ssh" />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
}
it("shows native identity origins and reviews, cancels, applies and undoes an email edit", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  render(
    <AppServicesProvider services={splitWhichcraftApi(fakeApi(api))}>
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationWorkspace page="git-config" />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
  await screen.findByText("local@example.test");
  expect(screen.getAllByText("E:/repos/sample/.git/config").length).toBeGreaterThan(0);
  await user.click(screen.getByRole("button", { name: "Edit user.email" }));
  await user.clear(screen.getByLabelText("Value"));
  await user.type(screen.getByLabelText("Value"), "new@example.test");
  await user.click(screen.getByRole("button", { name: "Preview" }));
  let review = await screen.findByRole("dialog", { name: "Review configuration change" });
  expect(within(review).getByText("verified")).toBeInTheDocument();
  await user.click(within(review).getByRole("button", { name: "Cancel" }));
  expect(api.applyConfiguration).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Preview" }));
  review = await screen.findByRole("dialog", { name: "Review configuration change" });
  await user.click(within(review).getByRole("button", { name: "Apply" }));
  await waitFor(() => expect(api.applyConfiguration).toHaveBeenCalled());
  await user.click(await screen.findByRole("button", { name: "Undo configuration change" }));
  await waitFor(() => expect(api.undoConfiguration).toHaveBeenCalledWith("operation-1"));
});

it("ignores a late result from the previous repository", async () => {
  const user = userEvent.setup();
  let resolve!: (v: ReturnType<typeof configurationFixture>) => void;
  const api = fakeConfigurationApi();
  api.inspectConfiguration = vi
    .fn()
    .mockImplementationOnce(
      () =>
        new Promise((r) => {
          resolve = r;
        }),
    )
    .mockResolvedValue(configurationFixture("E:/repos/new"));
  render(
    <AppServicesProvider
      services={splitWhichcraftApi(fakeApi({ ...api, pickFolder: async () => "E:/repos/new" }))}
    >
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationWorkspace page="git-config" />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
  await user.click(screen.getByRole("button", { name: "Choose repository" }));
  await screen.findByText("local@example.test");
  resolve(configurationFixture("E:/repos/old"));
  await waitFor(() => expect(screen.getByLabelText("Repository")).toHaveValue("E:/repos/new"));
});

it("shows a stale-plan conflict, requires refresh, and keeps writes mutually exclusive", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const coordinator = createWriteCoordinator();
  api.applyConfiguration = vi
    .fn()
    .mockRejectedValue(new Error("Source changed; refresh and review again"));
  render(
    <AppServicesProvider services={splitWhichcraftApi(fakeApi(api))}>
      <WriteCoordinatorProvider coordinator={coordinator}>
        <ConfigurationProvider>
          <ConfigurationWorkspace page="git-config" />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
  await screen.findByText("local@example.test");
  await user.click(screen.getByRole("button", { name: "Edit user.email" }));
  await user.click(screen.getByRole("button", { name: "Preview" }));
  const gate = coordinator.tryBeginToolsWrite("apply-plan");
  expect(gate.ok).toBe(true);
  const dialog = await screen.findByRole("dialog", { name: "Review configuration change" });
  await user.click(within(dialog).getByRole("button", { name: "Apply" }));
  await screen.findByText(WRITE_BUSY_MESSAGE);
  expect(api.applyConfiguration).not.toHaveBeenCalled();
  if (gate.ok) coordinator.endToolsWrite(gate.admission, "cancel");
  await user.click(screen.getByRole("button", { name: "Preview" }));
  await user.click(
    within(await screen.findByRole("dialog", { name: "Review configuration change" })).getByRole(
      "button",
      { name: "Apply" },
    ),
  );
  await screen.findByText(/Source changed/);
  expect(screen.queryByRole("button", { name: "Apply" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(screen.queryByLabelText("Value")).not.toBeInTheDocument());
});

it("converts a picked folder into an exact gitdir/i rule and shows a matched rule with a local override", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  fixture.git.sources.push({
    path: "C:/Users/sample/.gitconfig",
    scope: "global",
    includedFrom: null,
    revision: "global",
    content: "[user]\nname = Sample\n",
    writable: true,
    reason: null,
  });
  api.inspectConfiguration = vi.fn(async () => fixture);
  const plan = await api.planConfiguration({
    inspection: "",
    intent: { kind: "gitValue", occurrence: "", value: "" },
  });
  plan.impacts[0].matched = true;
  api.planConfiguration = vi.fn(async () => plan);
  render(
    <AppServicesProvider
      services={splitWhichcraftApi(
        fakeApi({
          ...api,
          pickFolder: async () => "E:\\Work",
          pickFile: async () => "C:/Users/sample/work.gitconfig",
        }),
      )}
    >
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationWorkspace page="git-config" />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
  await screen.findByText("local@example.test");
  await user.click(screen.getByRole("button", { name: "includeIf" }));
  await user.click(screen.getByRole("button", { name: "Add include rule" }));
  await user.click(screen.getByRole("button", { name: "Choose folder (case insensitive)" }));
  expect(screen.getByLabelText("Condition")).toHaveValue("gitdir/i:E:/Work/");
  await user.click(screen.getByRole("button", { name: "Choose existing include file" }));
  await screen.findByText(/Rule matched/);
  expect(screen.getByLabelText("Condition")).toHaveValue("gitdir/i:E:/Work/");
  await user.click(screen.getByRole("button", { name: "Preview" }));
  const dialog = await screen.findByRole("dialog", { name: "Review configuration change" });
  expect(within(dialog).getByText("Rule matched")).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Apply" }));
  await user.click(await screen.findByRole("button", { name: "Undo configuration change" }));
  await waitFor(() => expect(api.undoConfiguration).toHaveBeenCalled());
});

it("recognizes an interrupted operation at startup and acknowledges its inspected state", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  api.configurationOperation = vi.fn(async () => ({
    id: "pending",
    source: "~/.ssh/config",
    status: "pending",
    recovery: "after",
  }));
  render(
    <AppServicesProvider services={splitWhichcraftApi(fakeApi(api))}>
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationOperationBanner />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>,
  );
  await screen.findByText("An interrupted configuration operation needs review");
  await user.click(screen.getByRole("button", { name: "Acknowledge current content" }));
  await waitFor(() => expect(api.acknowledgeConfigurationRecovery).toHaveBeenCalledWith("pending"));
});

it("opens Git configuration from the real Git tool sheet and navigates to SSH hosts", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  fixture.ssh.hosts = [{ name: "github-personal", values: [], unresolved: [], declarations: [] }];
  api.inspectConfiguration = vi.fn(async () => fixture);
  const services = splitWhichcraftApi(
    fakeApi({
      ...api,
      listToolInstallations: async (tool) =>
        tool === "git" ? [inst("git", "2.56", "C:/Git", { effective: true })] : [],
    }),
  );
  render(
    <UndoProvider>
      <AppServicesProvider services={services}>
        <WriteCoordinatorProvider>
          <DesktopShellApp />
        </WriteCoordinatorProvider>
      </AppServicesProvider>
    </UndoProvider>,
  );
  await user.click(await screen.findByRole("button", { name: /^Git$/i }));
  await user.click(await screen.findByRole("button", { name: "Configure Git" }));
  await screen.findByText("local@example.test");
  expect(screen.getByRole("link", { name: "Git & SSH" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("tab", { name: "Git config" })).toHaveAttribute("aria-selected", "true");
  await user.click(screen.getByRole("link", { name: "Inspect SSH host and key references" }));
  await screen.findByRole("button", { name: "github-personal" });
  expect(screen.getByRole("tab", { name: "SSH" })).toHaveAttribute("aria-selected", "true");
});

it("selects a host and edits only its chosen IdentityFile through review and undo", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  const identity = {
    id: "identity-work",
    key: "identityfile",
    value: "~/.ssh/id_work",
    source: "~/.ssh/work.conf",
    scope: "user",
    line: 3,
    editable: true,
    reason: null,
  };
  fixture.ssh.hosts = [
    { name: "github-personal", values: [], unresolved: [], declarations: [] },
    { name: "bitbucket.org", values: [identity], unresolved: [], declarations: [] },
  ];
  api.inspectConfiguration = vi.fn(async () => fixture);
  const services = splitWhichcraftApi(fakeApi(api));
  const workspace = (page: "git-config" | "ssh") => (
    <AppServicesProvider services={services}>
      <WriteCoordinatorProvider>
        <ConfigurationProvider>
          <ConfigurationWorkspace page={page} />
        </ConfigurationProvider>
      </WriteCoordinatorProvider>
    </AppServicesProvider>
  );
  const { rerender } = render(workspace("ssh"));
  await user.click(await screen.findByRole("button", { name: "bitbucket.org" }));
  await user.click(screen.getByRole("button", { name: "Edit identityfile" }));
  await user.clear(screen.getByLabelText("Value"));
  await user.type(screen.getByLabelText("Value"), "~/.ssh/new_work");
  rerender(workspace("git-config"));
  expect(screen.queryByRole("heading", { name: "Edit", exact: true })).not.toBeInTheDocument();
  expect(screen.queryByLabelText("Value")).not.toBeInTheDocument();
  rerender(workspace("ssh"));
  expect(screen.getByLabelText("Value")).toHaveValue("~/.ssh/new_work");
  expect(screen.getByLabelText("Value")).toHaveFocus();
  await user.click(screen.getByRole("button", { name: "Preview" }));
  expect(api.planConfiguration).toHaveBeenCalledWith({
    inspection: "inspection-1",
    intent: { kind: "sshIdentity", occurrence: "identity-work", value: "~/.ssh/new_work" },
  });
  await user.click(
    within(await screen.findByRole("dialog", { name: "Review configuration change" })).getByRole(
      "button",
      { name: "Apply" },
    ),
  );
  await user.click(await screen.findByRole("button", { name: "Undo configuration change" }));
  await waitFor(() => expect(api.undoConfiguration).toHaveBeenCalled());
});


it.each(["includeIf", "identity"] as const)(
  "keeps the %s editor on Git config when navigating to SSH and back",
  async (section) => {
    const user = userEvent.setup();
    const api = fakeConfigurationApi();
    const fixture = configurationFixture();
    fixture.git.sources.push({
      path: "C:/Users/sample/.gitconfig", scope: "global", includedFrom: null,
      revision: "global", content: "", writable: true, reason: null,
    });
    fixture.git.rules = [{
      id: "work-rule", condition: "gitdir/i:E:/Work/", target: "~/work.gitconfig",
      source: "C:/Users/sample/.gitconfig", line: 2, editable: true, reason: null, active: false,
    }];
    fixture.ssh.hosts = [{ name: "bitbucket.org", values: [], unresolved: [], declarations: [] }];
    api.inspectConfiguration = vi.fn(async () => fixture);
    let finishPreview!: () => void;
    const pendingPreview = new Promise<void>((resolve) => { finishPreview = resolve; });
    const plan = api.planConfiguration;
    api.planConfiguration = vi.fn(async (request) => { await pendingPreview; return plan(request); });
    render(
      <UndoProvider>
        <AppServicesProvider services={splitWhichcraftApi(fakeApi(api))}>
          <WriteCoordinatorProvider><DesktopShellApp /></WriteCoordinatorProvider>
        </AppServicesProvider>
      </UndoProvider>,
    );
    await user.click(await screen.findByRole("link", { name: "Git & SSH" }));
    await screen.findByText("local@example.test");
    if (section === "includeIf") {
      await user.click(screen.getByRole("button", { name: "includeIf" }));
      await user.click(screen.getByRole("button", { name: "Edit", exact: true }));
    } else {
      await user.click(screen.getByRole("button", { name: "Edit user.email" }));
    }
    const label = section === "includeIf" ? "Condition" : "Value";
    const edited = section === "includeIf" ? "gitdir/i:E:/Other/" : "draft@example.test";
    await user.clear(screen.getByLabelText(label));
    await user.type(screen.getByLabelText(label), edited);
    await user.click(screen.getByRole("button", { name: "Preview", exact: true }));
    await user.click(screen.getByRole("tab", { name: "SSH" }));
    await screen.findByRole("button", { name: "bitbucket.org" });
    await act(async () => { finishPreview(); });
    expect(screen.queryByRole("dialog", { name: "Review configuration change" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Edit", exact: true })).not.toBeInTheDocument();
    expect(screen.queryByLabelText(label)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Preview", exact: true })).not.toBeInTheDocument();
    expect(api.applyConfiguration).not.toHaveBeenCalled();
    await user.click(screen.getByRole("tab", { name: "Git config" }));
    expect(screen.getByLabelText(label)).toHaveValue(edited);
    const review = await screen.findByRole("dialog", { name: "Review configuration change" });
    expect(review).toContainElement(document.activeElement as HTMLElement);
  },
);

it("shares the repository between the Git and SSH tabs but keeps each executable separate", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  fixture.recentRepositories = [
    { path: "E:/repos/sample", available: true },
    { path: "E:/repos/other", available: true },
  ];
  fixture.ssh.clients = [{ path: "C:/Windows/OpenSSH/ssh.exe", label: "OpenSSH 9.5", effective: true }];
  api.inspectConfiguration = vi.fn(async () => fixture);
  render(
    <UndoProvider>
      <AppServicesProvider services={splitWhichcraftApi(fakeApi(api))}>
        <WriteCoordinatorProvider><DesktopShellApp /></WriteCoordinatorProvider>
      </AppServicesProvider>
    </UndoProvider>,
  );
  await user.click(await screen.findByRole("link", { name: "Git & SSH" }));
  await screen.findByText("local@example.test");

  await user.selectOptions(screen.getByLabelText("Repository"), "E:/repos/other");
  await user.selectOptions(screen.getByLabelText("Git executable"), "C:/Git/cmd/git.exe");

  await user.click(screen.getByRole("tab", { name: "SSH" }));
  await screen.findByLabelText("SSH client");
  // The repository follows to the other tab; the Git executable does not.
  expect(screen.getByLabelText("Repository")).toHaveValue("E:/repos/other");
  expect(screen.getByLabelText("SSH client")).toHaveValue("");
  expect(screen.queryByLabelText("Git executable")).not.toBeInTheDocument();
  await user.selectOptions(screen.getByLabelText("SSH client"), "C:/Windows/OpenSSH/ssh.exe");

  await user.click(screen.getByRole("tab", { name: "Git config" }));
  await screen.findByLabelText("Git executable");
  expect(screen.getByLabelText("Repository")).toHaveValue("E:/repos/other");
  expect(screen.getByLabelText("Git executable")).toHaveValue("C:/Git/cmd/git.exe");
  await user.click(screen.getByRole("tab", { name: "SSH" }));
  expect(await screen.findByLabelText("SSH client")).toHaveValue("C:/Windows/OpenSSH/ssh.exe");
});

it("opens an SSH source from the file list and from the host that declares it", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  const config = "C:/Users/sample/.ssh/config";
  const work = "C:/Users/sample/.ssh/work.conf";
  fixture.ssh.sources = [config, work].map((path) => ({
    path, scope: "user", includedFrom: null, revision: path, content: "", writable: false,
    reason: null,
  }));
  fixture.ssh.hosts = [
    {
      name: "work", values: [], unresolved: [],
      declarations: [{ source: work, line: 1 }, { source: work, line: 9 }, { source: config, line: 4 }],
    },
    { name: "remote-only", values: [], unresolved: [], declarations: [] },
  ];
  api.inspectConfiguration = vi.fn(async () => fixture);
  renderSsh(api);
  expect(await screen.findByText(`Declared in ${work}:1, 9`)).toBeInTheDocument();
  expect(screen.getByText(`Declared in ${config}:4`)).toBeInTheDocument();
  expect(screen.getByText(/no Whichcraft Preview or Undo/)).toBeVisible();
  await user.click(screen.getByRole("button", { name: `Open in editor: ${work}` }));
  expect(api.openConfigurationSource).toHaveBeenCalledWith("inspection-1", work);
  await user.click(screen.getByRole("button", { name: "remote-only" }));
  expect(screen.queryByText(/^Declared in/)).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Open in editor/ })).not.toBeInTheDocument();

  vi.mocked(api.openConfigurationSource).mockRejectedValueOnce("Invalid input: start notepad failed");
  await user.click(screen.getByRole("button", { name: "Config files" }));
  await user.click(screen.getByText(config));
  await user.click(screen.getByRole("button", { name: `Open in editor: ${config}` }));
  expect(await screen.findByRole("alert")).toHaveTextContent("start notepad failed");
  expect(screen.getAllByRole("button", { name: /^Open in editor/ })).toHaveLength(2);
});

it("turns Open in editor off with a visible reason while the app is elevated", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const fixture = configurationFixture();
  fixture.elevated = true;
  const config = "C:/Users/sample/.ssh/config";
  fixture.ssh.sources = [
    { path: config, scope: "user", includedFrom: null, revision: "a", content: "", writable: true, reason: null },
  ];
  fixture.ssh.hosts = [
    { name: "work", values: [], unresolved: [], declarations: [{ source: config, line: 1 }] },
  ];
  api.inspectConfiguration = vi.fn(async () => fixture);
  renderSsh(api);
  const button = await screen.findByRole("button", { name: `Open in editor: ${config}` });
  expect(button).toBeDisabled();
  expect(screen.getByText(/runs as administrator/)).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Config files" }));
  await user.click(screen.getByText(config));
  expect(screen.getByRole("button", { name: `Open in editor: ${config}` })).toBeDisabled();
  expect(screen.getByText(/runs as administrator/)).toBeVisible();
});

function newHostFixture() {
  const fixture = configurationFixture();
  const key = "C:/Users/sample/.ssh/id_new";
  fixture.ssh.keys = [
    { path: key, exists: true, referenced: false, algorithm: null, fingerprint: null },
    { path: "C:/Users/sample/.ssh/gone", exists: false, referenced: true, algorithm: null, fingerprint: null },
  ];
  fixture.ssh.hosts = ["first", "gitlab.com"].map((name) => ({
    name, values: [], unresolved: [], declarations: [],
  }));
  fixture.ssh.addHost = {
    path: "C:/Users/sample/.ssh/config",
    unavailable: null,
    revision: "a",
    configuredHosts: ["first", "gitlab.com"],
  };
  fixture.ssh.remoteSuggestions = [
    { host: "git.example.test", user: "git", port: 2222, remotes: ["company", "mirror"] },
    { host: "github.com", user: null, port: null, remotes: ["origin"] },
  ];
  return { fixture, key };
}

it("adds a host from the form through preview, apply and undo", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const { fixture, key } = newHostFixture();
  const added = {
    ...fixture,
    ssh: {
      ...fixture.ssh,
      hosts: [...fixture.ssh.hosts, { name: "work", values: [], unresolved: [], declarations: [] }],
    },
  };
  let written = false;
  api.inspectConfiguration = vi.fn(async () => (written ? added : fixture));
  const plan = await api.planConfiguration({
    inspection: "",
    intent: { kind: "gitValue", occurrence: "", value: "" },
  });
  api.planConfiguration = vi
    .fn()
    .mockRejectedValueOnce("Invalid input: [host] first is already declared in config:1")
    .mockRejectedValueOnce("Invalid input: [identityFile] Choose an existing key file")
    .mockResolvedValue({
      ...plan,
      source: "C:/Users/sample/.ssh/config",
      before: "Host first\n",
      after: "Host first\n\nHost work alias\n    User git\n",
      impacts: [],
      warnings: ["Unresolved Match condition at config:9; no commands were executed"],
      addedLines: { first: 3, last: 4 },
    });
  const apply = api.applyConfiguration;
  api.applyConfiguration = vi.fn(async (id) => {
    written = true;
    return apply(id);
  });
  const undo = api.undoConfiguration;
  api.undoConfiguration = vi.fn(async (id) => {
    written = false;
    return undo(id);
  });
  renderSsh(api);
  await user.click(await screen.findByRole("button", { name: "Add host" }));
  expect(screen.getByRole("heading", { name: "New host" })).toBeInTheDocument();
  expect(screen.getByLabelText("Host")).toHaveFocus();
  expect(screen.getByLabelText(/^IdentitiesOnly/)).toBeChecked();
  await user.type(screen.getByLabelText("Host"), "first");
  await user.selectOptions(screen.getByLabelText("IdentityFile"), key);
  expect(screen.queryByRole("option", { name: /gone/ })).not.toBeInTheDocument();

  // A field's rule shows at that field, not in the page banner.
  await user.click(screen.getByRole("button", { name: "Preview" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(/^first is already declared in config:1$/);
  expect(screen.getByLabelText("Host")).toHaveAttribute("aria-invalid", "true");
  await user.type(screen.getByLabelText("Host"), "{Control>}a{/Control}work alias");
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Preview" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(/^Choose an existing key file$/);
  expect(screen.getByLabelText("IdentityFile")).toHaveAttribute("aria-invalid", "true");

  // The typed values survive a trip to another sub-tab and a refresh.
  await user.click(screen.getByRole("button", { name: "Keys" }));
  expect(screen.queryByLabelText("Host")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Refresh" }));
  await user.click(screen.getByRole("button", { name: "Hosts" }));
  expect(screen.getByLabelText("Host")).toHaveValue("work alias");
  expect(screen.getByLabelText("IdentityFile")).toHaveValue(key);

  await user.click(screen.getByRole("button", { name: "Preview" }));
  let dialog = await screen.findByRole("dialog", { name: "Review configuration change" });
  expect(api.planConfiguration).toHaveBeenLastCalledWith({
    inspection: "inspection-1",
    intent: {
      kind: "addSshHost", host: "work alias", hostName: "", user: "", port: "",
      identityFile: key, identitiesOnly: true,
    },
  });
  expect(within(dialog).getByText(/C:\/Users\/sample\/\.ssh\/config/)).toBeInTheDocument();
  expect(within(dialog).getByText("After: lines 3–4 are added")).toBeInTheDocument();
  expect([...dialog.querySelectorAll("ins")].map((line) => line.textContent)).toEqual([
    "Host work alias",
    "    User git",
  ]);
  expect(within(dialog).getByText(/Unresolved Match condition/)).toBeInTheDocument();
  expect(within(dialog).getByText(/does not prove that authentication succeeds/)).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(api.applyConfiguration).not.toHaveBeenCalled();
  expect(screen.getByLabelText("Host")).toHaveValue("work alias");

  // A write that fails keeps the typed values for another try.
  vi.mocked(api.applyConfiguration).mockResolvedValueOnce({
    status: "failed", readback: "unchanged", message: "The file is in use", operation: null,
  });
  await user.click(screen.getByRole("button", { name: "Preview" }));
  dialog = await screen.findByRole("dialog", { name: "Review configuration change" });
  await user.click(within(dialog).getByRole("button", { name: "Apply" }));
  expect(await screen.findByText("The file is in use")).toBeInTheDocument();
  expect(screen.getByLabelText("Host")).toHaveValue("work alias");
  // Only the field's own rule is shown at a field.
  vi.mocked(api.planConfiguration).mockRejectedValueOnce("Invalid input: could not read [user] file");
  await user.click(screen.getByRole("button", { name: "Preview" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("could not read [user] file");
  expect(screen.getByLabelText("User")).toHaveAttribute("aria-invalid", "false");

  await user.click(screen.getByRole("button", { name: "Preview" }));
  dialog = await screen.findByRole("dialog", { name: "Review configuration change" });
  await user.click(within(dialog).getByRole("button", { name: "Apply" }));
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "work" })).toHaveAttribute("aria-pressed", "true"),
  );
  expect(screen.queryByRole("heading", { name: "New host" })).not.toBeInTheDocument();

  // A refused Undo keeps the backend's cause on screen.
  vi.mocked(api.undoConfiguration).mockRejectedValueOnce(
    "Invalid input: Undo conflict: lines were added under the new Host block; nothing was written",
  );
  await user.click(screen.getByRole("button", { name: "Undo configuration change" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("lines were added under");
  await user.click(screen.getByRole("button", { name: "Undo configuration change" }));
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "first" })).toHaveAttribute("aria-pressed", "true"),
  );
});

it("fills a new host from a remote or a service, keeping the key choice", async () => {
  const user = userEvent.setup();
  const api = fakeConfigurationApi();
  const { fixture, key } = newHostFixture();
  api.inspectConfiguration = vi.fn(async () => fixture);
  renderSsh(api, { pickFile: vi.fn(async () => "D:/keys/other") });
  await user.click(await screen.findByRole("button", { name: "Add host" }));
  await user.click(screen.getByRole("button", { name: "Choose key file" }));
  expect(screen.getByLabelText("IdentityFile")).toHaveValue("D:/keys/other");
  await user.selectOptions(screen.getByLabelText("IdentityFile"), key);
  await user.click(screen.getByLabelText(/^IdentitiesOnly/));
  await user.type(screen.getByLabelText("HostName"), "typed.test");

  const company = screen.getByRole("button", { name: "git.example.test · remote company, mirror" });
  await user.click(company);
  expect(company).toHaveAttribute("aria-pressed", "true");
  const filled = (host: string, login: string, port: string) => {
    expect(screen.getByLabelText("Host")).toHaveValue(host);
    expect(screen.getByLabelText("HostName")).toHaveValue("");
    expect(screen.getByLabelText("User")).toHaveValue(login);
    expect(screen.getByLabelText("Port")).toHaveValue(port);
    expect(screen.getByLabelText("IdentityFile")).toHaveValue(key);
    expect(screen.getByLabelText(/^IdentitiesOnly/)).not.toBeChecked();
  };
  filled("git.example.test", "git", "2222");
  await user.click(screen.getByRole("button", { name: "github.com · remote origin" }));
  filled("github.com", "", "");
  // The remote's own button replaces the fixed service for the same host.
  expect(screen.queryByRole("button", { name: "GitHub" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Bitbucket" }));
  filled("bitbucket.org", "git", "");
  expect(screen.getByRole("button", { name: "GitLab · already configured" })).toBeDisabled();

  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.getByRole("button", { name: "Add host" })).toHaveFocus();
  await user.click(screen.getByRole("button", { name: "Add host" }));
  expect(screen.getByLabelText("Host")).toHaveValue("");
  await user.click(screen.getByRole("button", { name: "gitlab.com" }));
  expect(screen.queryByRole("heading", { name: "New host" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "gitlab.com" })).toHaveAttribute("aria-pressed", "true");
});

it("turns Add host off with the reason the user config cannot take a block", async () => {
  const api = fakeConfigurationApi();
  const { fixture } = newHostFixture();
  fixture.ssh.addHost.unavailable = "The SSH user config is read-only";
  api.inspectConfiguration = vi.fn(async () => fixture);
  renderSsh(api);
  const button = await screen.findByRole("button", { name: "Add host" });
  expect(button).toBeDisabled();
  expect(button).toHaveAccessibleDescription("The SSH user config is read-only");
  expect(screen.getByText("The SSH user config is read-only")).toBeVisible();
});
