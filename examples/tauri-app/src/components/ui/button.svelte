<script>
   import LoaderCircle from '@lucide/svelte/icons/loader-circle';

   /**
    * @type {{
    *    label?: string,
    *    ariaLabel?: string,
    *    icon?: import('svelte').Component<any>,
    *    variant?: 'primary' | 'secondary' | 'ghost' | 'danger',
    *    size?: 'md' | 'sm',
    *    type?: 'button' | 'submit',
    *    isPending?: boolean,
    *    pendingLabel?: string,
    *    disabled?: boolean,
    *    onclick?: (event: MouseEvent) => void,
    *    [key: string]: unknown,
    * }}
    */
   let {
      label = '',
      ariaLabel,
      icon: IconComponent,
      variant = 'secondary',
      size = 'md',
      type = 'button',
      isPending = false,
      pendingLabel,
      disabled = false,
      onclick,
      ...rest
   } = $props();

   /** @param {MouseEvent} event */
   function handleClick(event) {
      // Pending buttons stay focusable (aria-disabled) so keyboard focus is not lost.
      if (isPending) {
         event.preventDefault();
         return;
      }

      onclick?.(event);
   }
</script>

<button
   {...rest}
   {type}
   class={['button', `button--${variant}`, `button--${size}`, { 'button--iconOnly': !label, 'button--pending': isPending }]}
   aria-label={ariaLabel}
   aria-disabled={isPending || undefined}
   aria-busy={isPending || undefined}
   {disabled}
   onclick={handleClick}
>
   {#if isPending}
      <LoaderCircle class='icon icon--spin' aria-hidden='true' />
   {:else if IconComponent}
      <IconComponent aria-hidden='true' />
   {/if}

   {#if label}
      <span class='button-label'>{isPending && pendingLabel ? pendingLabel : label}</span>
   {/if}
</button>

<style lang='scss'>
   .button {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: var(--space-2);
      min-height: var(--size-control);
      padding: 0 var(--space-3);
      border: 1px solid transparent;
      border-radius: var(--radius-md);
      background: transparent;
      color: var(--color-text);
      font-size: var(--font-size-md);
      font-weight: var(--font-weight-medium);
      white-space: nowrap;
      cursor: pointer;
      transition:
         background-color var(--duration-fast) var(--easing-standard),
         border-color var(--duration-fast) var(--easing-standard),
         color var(--duration-fast) var(--easing-standard),
         opacity var(--duration-fast) var(--easing-standard),
         transform var(--duration-fast) var(--easing-standard);
      user-select: none;

      &:not(:disabled):not(.button--pending) {
         @include press;
      }

      &:disabled {
         opacity: 0.45;
         cursor: not-allowed;
      }

      &--pending {
         cursor: progress;
      }

      &--sm {
         min-height: calc(var(--size-control) - var(--space-2));
         padding: 0 var(--space-2);
         font-size: var(--font-size-sm);
      }

      &--iconOnly {
         width: var(--size-control);
         padding: 0;

         &.button--sm {
            width: calc(var(--size-control) - var(--space-2));
         }
      }

      &--primary {
         background: var(--area-solid);
         color: var(--area-on);
         font-weight: var(--font-weight-semibold);

         &:not(:disabled):not(.button--pending) {
            @include hover {
               background: var(--area-strong);
            }
         }
      }

      &--secondary {
         border-color: var(--color-border-strong);
         background: var(--color-surface);
         box-shadow: var(--shadow-1);

         &[aria-pressed='true'] {
            border-color: var(--area-solid);
            background: var(--area-subtle);
            color: var(--area-strong);
         }

         &:not(:disabled):not(.button--pending) {
            @include hover {
               background: var(--color-surface-hover);
            }
         }
      }

      &--ghost {
         color: var(--color-text-muted);

         &[aria-pressed='true'] {
            background: var(--area-subtle);
            color: var(--area-strong);
         }

         &:not(:disabled):not(.button--pending) {
            @include hover {
               background: var(--color-surface-hover);
               color: var(--color-text);
            }
         }
      }

      &--danger {
         border-color: var(--color-border-strong);
         background: var(--color-surface);
         color: var(--color-danger);

         &:not(:disabled):not(.button--pending) {
            @include hover {
               background: var(--color-danger-subtle);
            }
         }
      }
   }
</style>
