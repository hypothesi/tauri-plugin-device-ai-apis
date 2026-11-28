<script>
   import { createSlidingIndicator } from '../../lib/motion.js';

   /**
    * A WAI-ARIA tab list with roving focus: Tab enters the list once, the arrow keys,
    * Home and End move between tabs. The parent renders each panel with
    * `id='{idPrefix}-panel-{id}'`, `role='tabpanel'` and
    * `aria-labelledby='{idPrefix}-tab-{id}'`.
    *
    * @type {{
    *    items: readonly { id: string, label: string }[],
    *    value: string,
    *    idPrefix: string,
    *    label: string,
    * }}
    */
   let { items, value = $bindable(), idPrefix, label } = $props();

   /** @type {HTMLButtonElement[]} */
   const buttons = [],
         [ send, receive ] = createSlidingIndicator();

   /** @param {number} index */
   function select(index) {
      const item = items[(index + items.length) % items.length];

      value = item.id;
      buttons[(index + items.length) % items.length]?.focus();
   }

   /**
    * @param {KeyboardEvent} event
    * @param {number} index
    */
   function handleKeydown(event, index) {
      const moves = new Map([
         [ 'ArrowRight', index + 1 ],
         [ 'ArrowLeft', index - 1 ],
         [ 'Home', 0 ],
         [ 'End', items.length - 1 ],
      ]),
            target = moves.get(event.key);

      if (target === undefined) {
         return;
      }

      event.preventDefault();
      select(target);
   }
</script>

<div class='segmentedTabs' role='tablist' aria-label={label}>
   {#each items as item, index (item.id)}
      <button
         bind:this={buttons[index]}
         id={`${idPrefix}-tab-${item.id}`}
         class='segmentedTabs-tab'
         type='button'
         role='tab'
         aria-selected={value === item.id}
         aria-controls={`${idPrefix}-panel-${item.id}`}
         tabindex={value === item.id ? 0 : -1}
         onclick={() => {
            value = item.id;
         }}
         onkeydown={(event) => {
            handleKeydown(event, index);
         }}
      >
         {#if value === item.id}
            <span class='segmentedTabs-indicator' in:receive={{ key: 'selected' }} out:send={{ key: 'selected' }}></span>
         {/if}
         {item.label}
      </button>
   {/each}
</div>

<style lang='scss'>
   // One stacking context for the whole list, not one for each tab: the indicator then
   // stays behind every tab's label while it slides past them, and in front of the track.
   .segmentedTabs {
      isolation: isolate;
      display: inline-flex;
      align-self: flex-start;
      justify-self: start;
      overflow-x: auto;
      max-width: 100%;
      scrollbar-width: none;
      gap: var(--space-1);
      padding: var(--space-1);
      border: 1px solid var(--color-border);
      border-radius: var(--radius-md);
      background: var(--color-inset);

      @include enter;

      &-tab {
         position: relative;
         flex: none;
         min-height: calc(var(--size-control) - var(--space-1));
         padding: 0 var(--space-3);
         border: 1px solid transparent;
         border-radius: var(--radius-sm);
         background: transparent;
         color: var(--color-text-muted);
         font-weight: var(--font-weight-medium);
         white-space: nowrap;
         cursor: pointer;
         transition: color var(--duration-fast) var(--easing-standard);
         user-select: none;

         @include hover {
            color: var(--color-text);
         }

         &[aria-selected='true'] {
            color: var(--area-strong);
         }
      }

      // Covers the tab's transparent border too, so the highlight is as large as the tab.
      &-indicator {
         position: absolute;
         z-index: -1;
         inset: -1px;
         border: 1px solid var(--color-border);
         border-radius: inherit;
         background: var(--color-surface);
         box-shadow: var(--shadow-1);
      }
   }
</style>
