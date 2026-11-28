const PERCENT = 100,
   MS_PER_SECOND = 1000;

const languageNames = new Intl.DisplayNames(undefined, { type: "language" });

/**
 * @param {number} value A score from 0 to 1.
 * @param {number} [digits]
 */
export function formatPercent(value, digits = 0) {
   return `${(value * PERCENT).toFixed(digits)}%`;
}

/**
 * @param {number} ms
 */
export function formatDuration(ms) {
   if (ms < MS_PER_SECOND) {
      return `${Math.round(ms)} ms`;
   }

   return `${(ms / MS_PER_SECOND).toFixed(2)} s`;
}

/**
 * @param {string} code A BCP-47 language tag.
 */
export function getLanguageName(code) {
   try {
      return languageNames.of(code) ?? code;
   } catch {
      return code;
   }
}

/**
 * Remove punctuation and case so transcripts compare word for word.
 *
 * @param {string} value
 * @returns {string[]}
 */
export function listWords(value) {
   return value
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s']/gu, " ")
      .split(/\s+/)
      .filter(Boolean);
}
