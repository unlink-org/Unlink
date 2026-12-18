import type { Transition, Variants } from "motion/react";

// Only transform and opacity are animated. Wrap the app in
// <MotionConfig reducedMotion="user"> so transforms drop out on request.
const ease = [0.22, 1, 0.36, 1] as const;

export const timing = {
  fast: { duration: 0.15, ease },
  base: { duration: 0.2, ease },
  slow: { duration: 0.26, ease },
} satisfies Record<string, Transition>;

/** Shared-element pill (sidebar, library tabs). Critically damped: no overshoot. */
export const pill: Transition = { type: "spring", duration: 0.26, bounce: 0 };

export const screen: Variants = {
  initial: { opacity: 0, y: 6 },
  animate: { opacity: 1, y: 0, transition: timing.base },
  exit: { opacity: 0, y: -4, transition: timing.fast },
};

/** Wizard steps. Pass `custom` as 1 (forward) or -1 (back). */
export const step: Variants = {
  initial: (dir: number) => ({ opacity: 0, x: 24 * dir }),
  animate: { opacity: 1, x: 0, transition: timing.slow },
  exit: (dir: number) => ({ opacity: 0, x: -24 * dir, transition: timing.fast }),
};

export const stagger: Variants = {
  animate: { transition: { staggerChildren: 0.035 } },
};

export const staggerItem: Variants = {
  initial: { opacity: 0, y: 8 },
  animate: { opacity: 1, y: 0, transition: timing.base },
};

export const press = {
  whileTap: { scale: 0.97 },
  transition: timing.fast,
};
