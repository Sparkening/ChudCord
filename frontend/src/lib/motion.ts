import type { Transition } from "motion/react";

/** Silky shared-element glide for layoutId pills, tab highlights, and underlines. */
export const SPRING_GLIDE: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 34,
  mass: 0.75,
};

/** Crisp tactile pop for reaction pills, checkmarks, and compact controls. */
export const SPRING_POP: Transition = {
  type: "spring",
  stiffness: 500,
  damping: 24,
  mass: 0.7,
};

/** Smooth ease-out curve for modals, popouts, drawers, and content cross-fades. */
export const EASE_FLUID = [0.22, 1, 0.36, 1] as const;

export const TRANSITION_MODAL: Transition = {
  duration: 0.24,
  ease: EASE_FLUID,
};

export const TRANSITION_EXIT: Transition = {
  duration: 0.16,
  ease: [0.4, 0, 1, 1],
};

export const TRANSITION_VIEW: Transition = {
  duration: 0.21,
  ease: EASE_FLUID,
};

export const TRANSITION_DRAWER: Transition = {
  duration: 0.24,
  ease: EASE_FLUID,
};
