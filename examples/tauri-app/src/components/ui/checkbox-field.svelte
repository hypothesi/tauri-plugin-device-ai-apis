<script>
   import Check from '@lucide/svelte/icons/check';

   /**
    * @type {{ label: string, checked: boolean, hint?: string, disabled?: boolean, onchange?: (event: Event) => void }}
    */
   let { label, checked = $bindable(), hint = '', disabled = false, onchange } = $props();

   const id = $props.id();
</script>

<div class='checkboxField'>
   <span class='checkboxField-control'>
      <input
         {id}
         class='checkboxField-input'
         type='checkbox'
         aria-describedby={hint ? `${id}-hint` : undefined}
         bind:checked
         {disabled}
         {onchange}
      />
      <Check size={12} strokeWidth={3} class='icon checkboxField-mark' aria-hidden='true' />
   </span>
   <label class='checkboxField-label' for={id}>{label}</label>
   {#if hint}
      <p class='checkboxField-hint' id={`${id}-hint`}>{hint}</p>
   {/if}
</div>

<style lang='scss'>
   .checkboxField {
      display: grid;
      grid-template-columns: auto 1fr;
      align-items: center;
      column-gap: var(--space-2);

      &-control {
         display: grid;
         place-items: center;
      }

      // The native box renders differently checked and unchecked in WebKit, so the
      // control draws its own box and check mark from the theme tokens.
      &-input {
         grid-area: 1 / 1;
         width: var(--size-icon-md);
         height: var(--size-icon-md);
         margin: 0;
         border: 1px solid var(--color-border-strong);
         border-radius: var(--radius-sm);
         background: var(--color-surface);
         cursor: pointer;
         transition: background-color var(--duration-fast) var(--easing-standard);
         appearance: none;

         &:checked {
            border-color: var(--color-accent);
            background: var(--color-accent);
         }

         &:disabled {
            opacity: 0.45;
            cursor: not-allowed;
         }
      }

      :global(.checkboxField-mark) {
         grid-area: 1 / 1;
         color: var(--color-text-inverse);
         visibility: hidden;
         pointer-events: none;
      }

      &-input:checked + :global(.checkboxField-mark) {
         visibility: visible;
      }

      &-label {
         user-select: none;
      }

      &-hint {
         grid-column: 2;
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
      }
   }
</style>
