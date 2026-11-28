<script>
   /**
    * @type {{
    *    label: string,
    *    tone?: 'neutral' | 'info' | 'success' | 'warning' | 'danger',
    *    icon?: import('svelte').Component<any>,
    *    iconClass?: string,
    *    [key: string]: unknown,
    * }}
    */
   let { label, tone = 'neutral', icon: IconComponent, iconClass = 'icon', ...rest } = $props();
</script>

<span {...rest} class={['statusBadge', `statusBadge--${tone}`]}>
   {#if IconComponent}
      <IconComponent size={12} class={iconClass} aria-hidden='true' />
   {:else}
      <span class='statusBadge-dot' aria-hidden='true'></span>
   {/if}
   {label}
</span>

<style lang='scss'>
   .statusBadge {
      display: inline-flex;
      align-items: center;
      gap: var(--space-1);
      padding: 0.125rem var(--space-2);
      border-radius: var(--radius-pill);
      background: var(--color-neutral-subtle);
      color: var(--color-text-muted);
      font-size: var(--font-size-xs);
      font-weight: var(--font-weight-medium);
      white-space: nowrap;

      &-dot {
         width: 0.375rem;
         height: 0.375rem;
         border-radius: var(--radius-pill);
         background: currentcolor;
      }

      &--info {
         background: var(--color-accent-subtle);
         color: var(--color-accent-text);
      }

      &--success {
         background: var(--color-success-subtle);
         color: var(--color-success);
      }

      &--warning {
         background: var(--color-warning-subtle);
         color: var(--color-warning);
      }

      &--danger {
         background: var(--color-danger-subtle);
         color: var(--color-danger);
      }
   }
</style>
