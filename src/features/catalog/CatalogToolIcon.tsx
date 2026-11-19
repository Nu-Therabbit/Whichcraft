// Devicon v2.16.0 (MIT), kept local and emitted as files for the app's CSP.
import bunLogo from "../../assets/tool-logos/bun.svg?no-inline";
import denoLogo from "../../assets/tool-logos/deno.svg?no-inline";
import dotnetLogo from "../../assets/tool-logos/dotnet.svg?no-inline";
import gitLogo from "../../assets/tool-logos/git.svg?no-inline";
import zigLogo from "../../assets/tool-logos/zig.svg?no-inline";
import { ToolLogo, ToolLogoTile } from "../../components/ui/ToolLogo";
import type { CatalogTool } from "./types";

const ADDITIONAL_LOGOS = new Map([
  ["bun", bunLogo],
  ["deno", denoLogo],
  ["dotnet", dotnetLogo],
  ["git", gitLogo],
  ["zig", zigLogo],
]);

export function CatalogToolIcon({
  tool,
  compact = false,
}: {
  tool: Pick<CatalogTool, "short" | "integrated">;
  compact?: boolean;
}) {
  const tile = compact ? 22 : 34;
  const size = compact ? 16 : 24;
  if (tool.integrated) {
    return <ToolLogo tool={tool.integrated} tile={tile} size={size} />;
  }

  const source = ADDITIONAL_LOGOS.get(tool.short);
  if (source) return <ToolLogoTile src={source} tile={tile} size={size} />;

  return (
    <span
      aria-hidden="true"
      className={`inline-flex shrink-0 items-center justify-center rounded-control border border-rim-subtle bg-field font-semibold text-muted ${compact ? "size-[22px] text-[10px]" : "size-[34px] text-xs"}`}
    >
      {tool.short.slice(0, 2).toUpperCase()}
    </span>
  );
}
