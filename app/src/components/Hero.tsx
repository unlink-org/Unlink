import type { ReactNode } from "react";

export function Hero({
  eyebrow,
  title,
  actions,
  aside,
  art,
}: {
  eyebrow: string;
  title: string;
  actions: ReactNode;
  aside?: ReactNode;
  /** A game\u2019s own banner; without one the hero is a plain brand gradient. */
  art?: string | null;
}) {
  return (
    <header className="hero" style={art ? ({ "--hero-art": `url("${art}")` } as React.CSSProperties) : undefined}>
      <div className="hero-content">
        <p className="hero-eyebrow">{eyebrow}</p>
        <h1 className="hero-title">{title}</h1>
        <div className="hero-actions">{actions}</div>
      </div>
      {aside}
    </header>
  );
}
