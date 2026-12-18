import type { ButtonHTMLAttributes } from "react";
import { Icon, type IconName } from "./Icon";

type Variant = "dark" | "secondary" | "light" | "ghost";

interface Props extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant: Variant;
  icon?: IconName;
  size?: "md" | "sm";
  /** `fixed` is the 170px pair button; `block` fills its container. */
  width?: "hug" | "fixed" | "block";
  spinning?: boolean;
}

export function Button({ variant, icon, size = "md", width = "hug", spinning, children, ...rest }: Props) {
  return (
    <button type="button" className={`btn ${variant} ${size} ${width}`} {...rest}>
      <span className="btn-face">
        {icon && <Icon name={icon} className={spinning ? "spin" : undefined} />}
        <span>{children}</span>
      </span>
    </button>
  );
}
