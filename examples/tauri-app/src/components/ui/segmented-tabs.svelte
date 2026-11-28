<script>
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
   const buttons = [];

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
         {item.label}
      </button>
   {/each}
</div>

<style lang='scss'>
   .segmentedTabs {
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

      &-tab {
         min-height: calc(var(--size-control) - var(--space-1));
         padding: 0 var(--space-3);
         border: 1px solid transparent;
         border-radius: var(--radius-sm);
         background: transparent;
         color: var(--color-text-muted);
         font-weight: var(--font-weight-medium);
         cursor: pointer;
         user-select: none;

         @include hover {
            color: var(--color-text);
         }

         flex: none;
         white-space: nowrap;

         &[aria-selected='true'] {
            border-color: var(--color-border);
            background: var(--color-surface);
            color: var(--area-strong);
            box-shadow: var(--shadow-1);
         }
      }
   }
</style>
