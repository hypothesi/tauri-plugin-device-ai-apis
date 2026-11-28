<script>
   import Braces from '@lucide/svelte/icons/braces';
   import Check from '@lucide/svelte/icons/check';
   import Copy from '@lucide/svelte/icons/copy';

   import Button from './button.svelte';

   const COPIED_FEEDBACK_MS = 1500;

   /**
    * A result inside a panel. The children are the result itself and should be the most
    * prominent thing in the panel; the label and metadata stay small beside it.
    *
    * @type {{
    *    title: string,
    *    meta?: readonly (string | false | null | undefined)[],
    *    copyText?: string,
    *    raw?: unknown,
    *    isBusy?: boolean,
    *    children: import('svelte').Snippet,
    *    [key: string]: unknown,
    * }}
    */
   let { title, meta = [], copyText = '', raw, isBusy = false, children, ...rest } = $props();

   let isShowingRaw = $state(false),
       isCopied = $state(false);

   const titleID = $props.id(),
         metaItems = $derived(meta.filter(Boolean));

   async function copy() {
      await navigator.clipboard.writeText(copyText);
      isCopied = true;
      setTimeout(() => {
         isCopied = false;
      }, COPIED_FEEDBACK_MS);
   }
</script>

<section {...rest} class='resultBlock' aria-labelledby={titleID} aria-busy={isBusy || undefined}>
   <header class='resultBlock-header'>
      <h3 id={titleID} class='resultBlock-title'>{title}</h3>

      {#if metaItems.length}
         <ul class='resultBlock-meta'>
            {#each metaItems as item, index (index)}
               <li>{item}</li>
            {/each}
         </ul>
      {/if}

      <div class='resultBlock-actions'>
         {#if copyText}
            <Button
               size='sm'
               variant='ghost'
               icon={isCopied ? Check : Copy}
               ariaLabel={isCopied ? 'Copied' : 'Copy'}
               title={isCopied ? 'Copied' : 'Copy'}
               data-copied={isCopied || undefined}
               onclick={copy}
            />
         {/if}
         {#if raw !== undefined}
            <Button
               size='sm'
               variant='ghost'
               icon={Braces}
               ariaLabel='Show JSON'
               title='Show JSON'
               aria-pressed={isShowingRaw}
               onclick={() => {
                  isShowingRaw = !isShowingRaw;
               }}
            />
         {/if}
      </div>
   </header>

   <div class='resultBlock-body'>
      {#if isShowingRaw}
         <pre class='resultBlock-raw'>{JSON.stringify(raw, null, 2)}</pre>
      {:else}
         {@render children()}
      {/if}
   </div>
</section>

<style lang='scss'>
   .resultBlock {
      display: flex;
      flex-direction: column;
      gap: var(--space-3);
      padding: var(--space-3) var(--space-4) var(--space-4);
      border-inline-start: 2px solid var(--area-solid);
      border-start-end-radius: var(--radius-md);
      border-end-end-radius: var(--radius-md);
      background: var(--color-inset);

      @include enter;

      &-header {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-1) var(--space-3);
         min-height: calc(var(--size-control) - var(--space-2));
      }

      &-title {
         color: var(--area-strong);
         font-size: var(--font-size-xs);
         font-weight: var(--font-weight-semibold);
         letter-spacing: var(--tracking-caps);
         text-transform: uppercase;
      }

      &-meta {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1) var(--space-3);
         padding: 0;
         margin: 0;
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
         font-variant-numeric: tabular-nums;
         list-style: none;
      }

      &-actions {
         display: flex;
         gap: var(--space-1);
         margin-inline-start: auto;

         :global([data-copied] .icon) {
            color: var(--color-success);

            @include pop;
         }
      }

      &-body {
         display: flex;
         flex-direction: column;
         gap: var(--space-3);
      }

      &-raw {
         overflow: auto;
         max-height: 24rem;
         font-size: var(--font-size-sm);
         line-height: var(--line-height-prose);
         animation: fade-in var(--duration-normal) var(--easing-standard) backwards;
      }
   }
</style>
