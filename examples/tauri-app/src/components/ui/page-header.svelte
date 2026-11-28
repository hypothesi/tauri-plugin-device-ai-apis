<script>
   import StatusBadge from './status-badge.svelte';
   import { countAvailable, device } from '../../lib/capabilities.svelte.js';

   /**
    * @type {{
    *    title: string,
    *    description: string,
    *    icon?: import('svelte').Component<any>,
    *    featureKeys?: readonly string[],
    *    actions?: import('svelte').Snippet,
    *    figure?: import('svelte').Snippet,
    * }}
    */
   let { title, description, icon: IconComponent, featureKeys = [], actions, figure } = $props();

   const count = $derived(featureKeys.length ? countAvailable(featureKeys) : null),
         availability = $derived.by(() => {
            // In the browser preview the banner already says native features are missing.
            if (!count || !device.platform.isTauri) {
               return null;
            }

            if (count.available === count.total) {
               return { tone: 'success', label: 'Available' };
            }

            if (count.available === 0) {
               return { tone: 'neutral', label: 'Unavailable here' };
            }

            return { tone: 'warning', label: `${count.available} of ${count.total} available` };
         });
</script>

<header class='pageHeader'>
   <div class='pageHeader-main'>
      {#if IconComponent}
         <span class='pageHeader-mark' aria-hidden='true'><IconComponent size={18} /></span>
      {/if}
      <div class='pageHeader-text'>
         <div class='pageHeader-titleRow'>
            <h1 class='pageHeader-title' tabindex='-1'>{title}</h1>
            {#if availability}
               <StatusBadge tone={availability.tone} label={availability.label} />
            {/if}
         </div>
         <p class='pageHeader-description'>{description}</p>
      </div>
      {#if figure}
         <div class='pageHeader-figure'>{@render figure()}</div>
      {/if}
      {#if actions}
         <div class='pageHeader-actions'>{@render actions()}</div>
      {/if}
   </div>
   <span class='pageHeader-rule' aria-hidden='true'><span class='pageHeader-ruleLead'></span></span>
</header>

<style lang='scss'>
   .pageHeader {
      display: flex;
      flex-direction: column;
      gap: var(--space-4);

      &-main {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-3) var(--space-4);
      }

      &-mark {
         display: grid;
         flex: none;
         place-items: center;
         width: var(--size-mark);
         height: var(--size-mark);
         border-radius: var(--radius-md);
         background: var(--area-subtle);
         color: var(--area-strong);

         @include pop;
      }

      &-text {
         display: flex;
         flex: 1 1 14rem;
         flex-direction: column;
         gap: 0.125rem;
         min-width: 0;

         @include enter;
      }

      &-titleRow {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-1) var(--space-3);
      }

      &-title {
         font-size: var(--font-size-3xl);
         font-weight: var(--font-weight-bold);
         letter-spacing: var(--tracking-tight);
         line-height: 1.15;

         // Focus lands here only programmatically after navigation; the heading is not a
         // control, so it needs no ring.
         &:focus {
            outline: none;
         }
      }

      &-description {
         color: var(--color-text-muted);
         font-size: var(--font-size-lg);
      }

      &-figure,
      &-actions {
         display: flex;
         align-items: center;
         gap: var(--space-2);
         animation: fade-in var(--duration-enter) var(--easing-standard) backwards;
      }

      // A hairline under the header with a short lead in the area color: the one
      // decorative detail, repeated on every page.
      &-rule {
         display: flex;
         height: 1px;
         background: var(--color-border);
      }

      &-ruleLead {
         width: var(--size-rule-lead);
         background: var(--area-solid);
         transform-origin: left;
         animation: grow-inline calc(var(--duration-enter) * 1.5) var(--easing-standard) var(--duration-stagger) backwards;
      }
   }
</style>
