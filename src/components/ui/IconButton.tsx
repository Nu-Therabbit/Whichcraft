import type { ButtonHTMLAttributes } from "react";
import { cn } from "../../lib/cn";
import { Icon, type IconName } from "./Icon";

type Variant = "ghost" | "danger";

interface Props extends ButtonHTMLAttributes<HTMLButtonElement> {
  "aria-label": string;
  icon: IconName;
  variant?: Variant;
}

export function IconButton({ icon, variant = "ghost", className, ...props }: Props) {
  return (
    <button
      type="button"
      {...props}
      data-hover-tone={variant === "danger" ? "danger-icon" : undefined}
      className={cn(
        "accent-hover inline-flex size-8 items-center justify-center rounded-control leading-none transition-colors active:enabled:opacity-80",
        "focus:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-1 focus-visible:ring-offset-canvas",
        "disabled:opacity-50 disabled:cursor-not-allowed",
        variant === "ghost" && "text-dim enabled:hover:text-fg",
        variant === "danger" && "text-dim enabled:hover:text-danger",
        className,
      )}
    >
      <Icon name={icon} size={16} />
    </button>
  );
}
