<script>
   import Ban from '@lucide/svelte/icons/ban';

   /**
    * A titled block of controls and results. `api` is the one plugin function the panel
    * demonstrates. `unavailable` disables nothing by itself; it explains why the panel's
    * actions are disabled.
    *
    * @type {{
    *    title: string,
    *    api?: string,
    *    description?: string,
    *    unavailable?: string,
    *    actions?: import('svelte').Snippet,
    *    children: import('svelte').Snippet,
    *    class?: string,
    *    [key: string]: unknown,
    * }}
    */
   let {
      title,
      api = '',
      description = '',
      unavailable = '',
      actions,
      children,
      class: className = '',
      ...rest
   } = $props();

   const titleID = $props.id();
</script>

<section {...rest} class={['panel', className]} aria-labelledby={titleID}>
   <header class='panel-header'>
      <h2 id={titleID} class='panel-title'>{title}</h2>
      {#if api}
         <code class='panel-api'><span class='sr-only'>Plugin API: </span>{api}()</code>
      {/if}
      {#if actions}
         <div class='panel-actions'>{@render actions()}</div>
      {/if}
      {#if description}
         <p class='panel-description'>{description}</p>
      {/if}
      {#if unavailable}
         <p class='panel-unavailable'>
            <Ban size={14} aria-hidden='true' />
            {unavailable}
         </p>
      {/if}
   </header>

   <div class='panel-body'>
      {@render children()}
   </div>
</section>

<style lang='scss'>
   .panel {
      display: flex;
      flex-direction: column;
      gap: var(--space-4);
      min-width: 0;
      padding: var(--space-5);
      border: 1px solid var(--color-border);
      border-radius: var(--radius-lg);
      background: var(--color-surface);
      box-shadow: var(--shadow-1);

      @include enter-staggered;

      &-header {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-1) var(--space-3);
      }

      &-title {
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-semibold);
         letter-spacing: -0.005em;
      }

      &-api {
         color: var(--color-text-faint);
         font-size: var(--font-size-xs);
      }

      &-actions {
         display: flex;
         gap: var(--space-2);
         margin-inline-start: auto;
      }

      &-description,
      &-unavailable {
         flex-basis: 100%;
         color: var(--color-text-muted);
      }

      &-unavailable {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         color: var(--color-warning);
      }

      &-body {
         display: flex;
         flex: 1;
         flex-direction: column;
         gap: var(--space-4);
      }
   }
</style>
