<script>
   /**
    * @type {{
    *    title: string,
    *    api?: string | string[],
    *    description?: string,
    *    actions?: import('svelte').Snippet,
    *    children: import('svelte').Snippet,
    *    class?: string,
    *    [key: string]: unknown,
    * }}
    */
   let { title, api = [], description = '', actions, children, class: className = '', ...rest } = $props();

   const titleID = $props.id(),
         apiList = $derived(Array.isArray(api) ? api : [api]);
</script>

<section {...rest} class={['panel', className]} aria-labelledby={titleID}>
   <header class='panel-header'>
      <div class='panel-heading'>
         <h2 id={titleID} class='panel-title'>{title}</h2>
         {#if description}
            <p class='panel-description'>{description}</p>
         {/if}
         {#if apiList.length}
            <p class='panel-api'>
               <span class='sr-only'>Plugin API:</span>
               {#each apiList as name (name)}
                  <code>{name}()</code>
               {/each}
            </p>
         {/if}
      </div>

      {#if actions}
         <div class='panel-actions'>{@render actions()}</div>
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
      min-width: 0;
      border: 1px solid var(--color-border);
      border-radius: var(--radius-lg);
      background: var(--color-surface);
      box-shadow: var(--shadow-1);

      &-header {
         display: flex;
         flex-wrap: wrap;
         align-items: flex-start;
         justify-content: space-between;
         gap: var(--space-3);
         padding: var(--space-4) var(--space-4) 0;
      }

      &-heading {
         display: flex;
         flex: 1 1 14rem;
         flex-direction: column;
         gap: var(--space-1);
         min-width: 0;
      }

      &-title {
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-semibold);
      }

      &-description {
         color: var(--color-text-muted);
      }

      &-api {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1) var(--space-2);

         code {
            color: var(--color-accent-text);
            font-size: var(--font-size-sm);
         }
      }

      &-actions {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-2);
      }

      &-body {
         display: flex;
         flex: 1;
         flex-direction: column;
         gap: var(--space-4);
         padding: var(--space-4);
      }
   }
</style>
