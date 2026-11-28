import DOMPurify from "dompurify";
import { marked } from "marked";

// Model output is untrusted: no images (they would fetch remote URLs), no forms or styles.
const SANITIZE_OPTIONS = Object.freeze({
   USE_PROFILES: { html: true },
   FORBID_TAGS: ["img", "picture", "video", "audio", "iframe", "form", "input", "button", "style"],
   FORBID_ATTR: ["style"],
});

DOMPurify.addHook("afterSanitizeAttributes", (node) => {
   if (node.tagName === "A") {
      node.setAttribute("rel", "noopener noreferrer");
      node.setAttribute("title", node.getAttribute("href") ?? "");
   }
});

/**
 * Render Markdown from the language model to sanitized HTML.
 *
 * @param {string} markdown
 * @returns {string}
 */
export function renderMarkdown(markdown) {
   const html = marked.parse(markdown, { async: false, gfm: true });

   return DOMPurify.sanitize(typeof html === "string" ? html : "", SANITIZE_OPTIONS);
}
