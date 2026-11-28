import { log } from "./activity-log.svelte.js";
import { describeError } from "./errors.js";
import { announce, beginTask } from "./status.svelte.js";

/**
 * State for one plugin call shown in the UI: pending flag, last result or error, and
 * how long it took. Every tab uses it so loading, success and error look and behave
 * the same everywhere.
 *
 * @template T
 */
export class Operation {
   /** @type {T | null} */
   result = $state(null);
   /** @type {import("./errors.js").DescribedError | null} */
   error = $state(null);
   /** @type {number | null} */
   durationMs = $state(null);
   isPending = $state(false);

   #runID = 0;

   /**
    * @param {string} api The plugin function name shown to the user, e.g. `vision.recognizeText`.
    */
   constructor(api) {
      this.api = api;
   }

   /**
    * Run the call. A result that arrives after a newer run started is dropped, so a
    * slow earlier call can never replace the output of a later one.
    *
    * @param {() => Promise<T>} action
    * @param {{ summarize?: (result: T) => string }} [options]
    * @returns {Promise<T | undefined>}
    */
   async run(action, { summarize } = {}) {
      const startedAt = performance.now(),
         endTask = beginTask(`${this.api}()`);

      this.#runID += 1;

      const runID = this.#runID;

      this.isPending = true;
      this.error = null;
      this.result = null;
      this.durationMs = null;

      try {
         const result = await action();

         if (runID !== this.#runID) {
            return undefined;
         }

         const summary = summarize ? summarize(result) : "done";

         this.result = result;
         this.durationMs = performance.now() - startedAt;
         log(`${this.api}(): ${summary}`, "success");
         announce(`${this.api} finished: ${summary}`);
         return result;
      } catch (error) {
         if (runID === this.#runID) {
            this.error = describeError(error);
            this.durationMs = performance.now() - startedAt;
            log(`${this.api}(): ${this.error.title}. ${this.error.message}`, "error");
            announce(`${this.api} failed: ${this.error.title}`);
         }

         return undefined;
      } finally {
         endTask();

         if (runID === this.#runID) {
            this.isPending = false;
         }
      }
   }

   reset() {
      this.#runID += 1;
      this.result = null;
      this.error = null;
      this.durationMs = null;
      this.isPending = false;
   }
}
