//! Developer tools Whichcraft recognises on PATH but does not manage (Inventory Only). Adding one
//! is adding a line here; it does not become a `ToolKind`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownTool {
    /// Stable key for the UI.
    pub id: &'static str,
    /// The product's own name, which is never translated.
    pub name: &'static str,
    /// The commands it is recognised by. The first one found on PATH stands for the tool.
    pub commands: &'static [&'static str],
}

const fn tool(
    id: &'static str,
    name: &'static str,
    commands: &'static [&'static str],
) -> KnownTool {
    KnownTool { id, name, commands }
}

pub const KNOWN_TOOLS: &[KnownTool] = &[
    tool("rust", "Rust", &["rustc", "cargo", "rustup"]),
    tool("dotnet", ".NET SDK", &["dotnet"]),
    tool("bun", "Bun", &["bun"]),
    tool("deno", "Deno", &["deno"]),
    tool("zig", "Zig", &["zig"]),
    tool("php", "PHP", &["php"]),
    tool("ruby", "Ruby", &["ruby"]),
    tool("perl", "Perl", &["perl"]),
    tool("pnpm", "pnpm", &["pnpm"]),
    tool("yarn", "Yarn", &["yarn"]),
    tool("uv", "uv", &["uv"]),
    tool("maven", "Maven", &["mvn"]),
    tool("gradle", "Gradle", &["gradle"]),
    tool("cmake", "CMake", &["cmake"]),
    tool("ninja", "Ninja", &["ninja"]),
    tool("gcc", "GCC", &["gcc"]),
    tool("clang", "Clang", &["clang"]),
    tool("docker", "Docker CLI", &["docker"]),
    tool("kubectl", "kubectl", &["kubectl"]),
    tool("gh", "GitHub CLI", &["gh"]),
];
