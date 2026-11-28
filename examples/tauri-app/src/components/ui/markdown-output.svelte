<script>
   import { renderMarkdown } from '../../lib/markdown.js';

   /** @type {{ text: string, children?: import('svelte').Snippet }} */
   let { text, children } = $props();

   const html = $derived(renderMarkdown(text));

   /** @param {MouseEvent} event */
   function handleClick(event) {
      // Links in model output must not navigate the app window away from the demo.
      if (event.target instanceof Element && event.target.closest('a')) {
         event.preventDefault();
      }
   }
</script>

<!-- `html` is sanitized by DOMPurify in renderMarkdown(). -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class='markdownOutput' onclick={handleClick}>
   {@html html}
   {@render children?.()}
</div>

<style lang='scss'>
   .markdownOutput {
      font-size: var(--font-size-result);
      overflow-wrap: anywhere;
      line-height: var(--line-height-prose);

      > :global(*) {
         margin: 0 0 var(--space-3);
      }

      > :global(:last-child) {
         margin-bottom: 0;
      }

      :global(h1),
      :global(h2),
      :global(h3),
      :global(h4) {
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-semibold);
      }

      :global(ul),
      :global(ol) {
         padding-inline-start: var(--space-5);
      }

      :global(li + li) {
         margin-top: var(--space-1);
      }

      :global(code) {
         padding: 0.0625rem var(--space-1);
         border-radius: var(--radius-sm);
         background: var(--color-neutral-subtle);
         font-size: 0.92em;
      }

      :global(pre) {
         overflow: auto;
         padding: var(--space-3);
         border: 1px solid var(--color-border);
         border-radius: var(--radius-md);
         background: var(--color-surface);
         font-size: var(--font-size-sm);
      }

      :global(pre code) {
         padding: 0;
         background: none;
      }

      :global(blockquote) {
         padding-inline-start: var(--space-3);
         border-inline-start: 3px solid var(--color-border-strong);
         color: var(--color-text-muted);
      }

      :global(a) {
         color: var(--area-strong);
         text-decoration: underline;
         cursor: default;
      }

      :global(table) {
         border-collapse: collapse;
      }

      :global(th),
      :global(td) {
         padding: var(--space-1) var(--space-2);
         border: 1px solid var(--color-border);
         text-align: start;
      }
   }
</style>
