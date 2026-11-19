const js = "JavaScript / TypeScript";
const jvm = "Java / JVM";

type CatalogTag = {
  ecosystems: readonly string[];
  types: readonly string[];
};

// Curated by canonical mise short name. Missing tools are still browsable in All tools.
const tags = new Map<string, CatalogTag>(
  Object.entries({
    java: { ecosystems: [jvm], types: ["runtime_sdk"] },
    node: { ecosystems: [js], types: ["runtime_sdk"] },
    python: { ecosystems: ["Python"], types: ["runtime_sdk"] },
    go: { ecosystems: ["Go"], types: ["runtime_sdk", "build_tool"] },
    flutter: { ecosystems: ["Dart / Flutter"], types: ["runtime_sdk"] },
    bun: { ecosystems: [js], types: ["runtime_sdk", "package_manager", "build_tool"] },
    deno: { ecosystems: [js], types: ["runtime_sdk", "linter", "formatter"] },
    dotnet: { ecosystems: [".NET"], types: ["runtime_sdk", "build_tool"] },
    zig: { ecosystems: ["Zig"], types: ["runtime_sdk", "build_tool"] },
    maven: { ecosystems: [jvm], types: ["build_tool", "package_manager"] },
    gradle: { ecosystems: [jvm], types: ["build_tool", "package_manager"] },
    mvnd: { ecosystems: [jvm], types: ["build_tool"] },
    ant: { ecosystems: [jvm], types: ["build_tool"] },
    ruff: { ecosystems: ["Python"], types: ["linter", "formatter"] },
    black: { ecosystems: ["Python"], types: ["formatter"] },
    uv: { ecosystems: ["Python"], types: ["package_manager"] },
    poetry: { ecosystems: ["Python"], types: ["package_manager"] },
    pipx: { ecosystems: ["Python"], types: ["package_manager"] },
    prettier: { ecosystems: [js], types: ["formatter"] },
    biome: { ecosystems: [js], types: ["linter", "formatter"] },
    pnpm: { ecosystems: [js], types: ["package_manager"] },
    yarn: { ecosystems: [js], types: ["package_manager"] },
    npm: { ecosystems: [js], types: ["package_manager"] },
    turbo: { ecosystems: [js], types: ["build_tool"] },
    "7zip": { ecosystems: [], types: ["file_utility"] },
    "1password": { ecosystems: [], types: ["security"] },
    jq: { ecosystems: [], types: ["data_utility"] },
    yq: { ecosystems: [], types: ["data_utility"] },
    ripgrep: { ecosystems: [], types: ["file_utility"] },
    fd: { ecosystems: [], types: ["file_utility"] },
    bat: { ecosystems: [], types: ["file_utility"] },
    fzf: { ecosystems: [], types: ["file_utility"] },
    kubectl: { ecosystems: [], types: ["devops"] },
    helm: { ecosystems: [], types: ["devops", "package_manager"] },
    terraform: { ecosystems: [], types: ["devops"] },
    opentofu: { ecosystems: [], types: ["devops"] },
    "aws-cli": { ecosystems: [], types: ["devops"] },
    actionlint: { ecosystems: [], types: ["devops", "linter"] },
    act: { ecosystems: [], types: ["devops"] },
    rust: { ecosystems: ["Rust"], types: ["runtime_sdk"] },
    "rust-analyzer": { ecosystems: ["Rust"], types: ["language_server"] },
    "cargo-binstall": { ecosystems: ["Rust"], types: ["package_manager"] },
    shellcheck: { ecosystems: ["Shell"], types: ["linter"] },
    shfmt: { ecosystems: ["Shell"], types: ["formatter"] },
    ruby: { ecosystems: ["Ruby"], types: ["runtime_sdk"] },
    bundler: { ecosystems: ["Ruby"], types: ["package_manager"] },
    swift: { ecosystems: ["Swift"], types: ["runtime_sdk"] },
  }),
);

export function catalogTags(short: string) {
  return tags.get(short);
}
