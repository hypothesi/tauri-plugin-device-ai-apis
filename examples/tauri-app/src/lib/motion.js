import { cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import { crossfade } from "svelte/transition";

// Same length as the --duration-normal token. A JavaScript transition cannot read a CSS
// custom property without measuring the DOM.
const INDICATOR_DURATION_MS = 200;

/**
 * A `[send, receive]` transition pair that slides one highlight between the items of a
 * list: render the highlight inside the selected item only, with `in:receive` and
 * `out:send` under the same key.
 */
export function createSlidingIndicator() {
   return crossfade({
      duration: () => {
         return prefersReducedMotion.current ? 0 : INDICATOR_DURATION_MS;
      },
      easing: cubicOut,
   });
}
