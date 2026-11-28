<script>
   import ScrollText from '@lucide/svelte/icons/scroll-text';
   import Trash2 from '@lucide/svelte/icons/trash-2';

   import Button from '../ui/button.svelte';
   import EmptyState from '../ui/empty-state.svelte';
   import Page from '../ui/page.svelte';
   import { activityLog, clearLog } from '../../lib/activity-log.svelte.js';


   const API_PREFIX = /^([\w.]+\(\)): (.*)$/s;

   /** @param {string} message */
   function splitMessage(message) {
      const match = API_PREFIX.exec(message);

      return match ? { api: match[1], text: match[2] } : { api: '', text: message };
   }

   const timeFormat = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

   const AREA_PREFIXES = Object.freeze([ 'speech', 'vision', 'text', 'llm' ]);

   /**
    * Color a call by the feature area it belongs to, so the log reads at a glance.
    *
    * @param {string} api
    */
   function getArea(api) {
      return AREA_PREFIXES.find((prefix) => {
         return api.startsWith(`${prefix}.`);
      }) ?? 'neutral';
   }
</script>

<Page title='Activity' description='Every plugin call, newest first.' icon={ScrollText} layout='stack'>
   {#snippet actions()}
      <Button variant='ghost' icon={Trash2} label='Clear' disabled={activityLog.entries.length === 0} onclick={clearLog} />
   {/snippet}

   {#if activityLog.entries.length}
      <ol class='activity-list'>
         {#each activityLog.entries as entry (entry.id)}
            {@const parts = splitMessage(entry.message)}
            <li class='activity-item' data-level={entry.level}>
               <time class='activity-time' datetime={entry.time.toISOString()}>{timeFormat.format(entry.time)}</time>
               <span class='activity-dot' aria-hidden='true'></span>
               <span class='sr-only'>{entry.level}:</span>
               <p class='activity-message'>
                  {#if parts.api}<code class={['activity-api', `area--${getArea(parts.api)}`]}>{parts.api}</code>{/if}
                  {parts.text}
               </p>
            </li>
         {/each}
      </ol>
   {:else}
      <EmptyState message='Calls from the other tabs are logged here.' />
   {/if}
</Page>

<style lang='scss'>
   .activity {
      &-list {
         display: flex;
         flex-direction: column;
         padding: var(--space-1) var(--space-4);
         margin: 0;
         border: 1px solid var(--color-border);
         border-radius: var(--radius-lg);
         background: var(--color-surface);
         box-shadow: var(--shadow-1);
         list-style: none;

         @include enter;
      }

      &-item {
         display: grid;
         grid-template-columns: auto auto minmax(0, 1fr);
         align-items: baseline;
         gap: var(--space-3);
         padding: var(--space-3) 0;

         // Entries are added at the top, so the first one is the only one that can be
         // new. Animating every row would start up to 200 animations when the tab opens.
         &:first-child {
            @include enter;
         }

         & + & {
            border-top: 1px solid var(--color-border);
         }
      }

      &-time {
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
         font-variant-numeric: tabular-nums;
      }

      &-dot {
         width: 0.4375rem;
         height: 0.4375rem;
         border-radius: var(--radius-pill);
         background: var(--color-border-strong);
         transform: translateY(-0.0625rem);

         [data-level='success'] > & {
            background: var(--color-success);
         }

         [data-level='warning'] > & {
            background: var(--color-warning);
         }

         [data-level='error'] > & {
            background: var(--color-danger);
         }
      }

      &-message {
         overflow-wrap: anywhere;

         [data-level='error'] > & {
            color: var(--color-danger);
         }
      }

      &-api {
         margin-inline-end: var(--space-2);
         color: var(--area-strong);
         font-size: var(--font-size-sm);
      }
   }
</style>
