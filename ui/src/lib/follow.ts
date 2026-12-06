// Keeps the chat pinned to its newest line while a reply streams in, until the person scrolls away.
// It tells the three kinds of movement apart: content growing (no scroll event, scrollTop unchanged),
// Lumen's own jumps (always to the end) and the person's scrolling (the only thing that moves up).

/** Pixels from the end that still count as "at the latest". */
export const NEAR = 40;

export interface Box { scrollTop: number; scrollHeight: number; clientHeight: number }

export function follower(box: Box, changed: (following: boolean, away: boolean) => void = () => {}) {
  let following = true;
  let lastTop = box.scrollTop;
  const gap = () => Math.max(0, box.scrollHeight - box.scrollTop - box.clientHeight);
  const report = () => changed(following, !following && gap() > NEAR);
  const toEnd = () => {
    box.scrollTop = box.scrollHeight;
    lastTop = box.scrollTop;
  };
  return {
    get following() { return following; },
    gap,
    /** Lumen's own jump to the newest line; following resumes. */
    jump() { following = true; toEnd(); report(); },
    /** Content grew or the box was resized: stay at the end only while following. */
    grew() { if (following) toEnd(); report(); },
    /** A scroll event. Moving up is always the person; reaching the end resumes following. */
    scrolled() {
      const top = box.scrollTop;
      const g = gap();
      if (g <= 1) following = true; // at the very end, including the browser clamping a shrunk page
      else if (top < lastTop) following = false;
      else if (g <= NEAR) following = true;
      lastTop = top;
      report();
    },
    /** Upward wheel or key intent, seen before the scroll it causes. */
    release() { if (following) { following = false; report(); } },
  };
}
