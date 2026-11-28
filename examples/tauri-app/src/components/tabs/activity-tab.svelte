<script>
   import ScrollText from '@lucide/svelte/icons/scroll-text';
   import Trash2 from '@lucide/svelte/icons/trash-2';

   import Button from '../ui/button.svelte';
   import EmptyState from '../ui/empty-state.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import { activityLog, clearLog } from '../../lib/activity-log.svelte.js';

   const LEVEL_TONES = Object.freeze({ info: 'neutral', success: 'success', warning: 'warning', error: 'danger' });

   const API_PREFIX = /^([\w.]+\(\)): (.*)$/s;

   /** @param {string} message */
   function splitMessage(message) {
      const match = API_PREFIX.exec(message);

      return match ? { api: match[1], text: match[2] } : { api: '', text: message };
   }

   const timeFormat = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });
</script>

<Page title='Activity' description='Every plugin call the demo makes, newest first, with its outcome.' layout='stack'>
   <Panel title='Log' description={`${activityLog.entries.length} entries, kept in memory for this session.`}>
      {#snippet actions()}
         <Button size='sm' icon={Trash2} label='Clear' disabled={activityLog.entries.length === 0} onclick={clearLog} />
      {/snippet}

      {#if activityLog.entries.length}
         <ol class='activity-list'>
            {#each activityLog.entries as entry (entry.id)}
               {@const parts = splitMessage(entry.message)}
               <li class='activity-item'>
                  <time class='activity-time' datetime={entry.time.toISOString()}>{timeFormat.format(entry.time)}</time>
                  <span class='activity-level'>
                     <StatusBadge tone={LEVEL_TONES[entry.level]} label={entry.level} />
                  </span>
                  <p class='activity-message'>
                     {#if parts.api}<code class='activity-api'>{parts.api}</code>{/if}
                     {parts.text}
                  </p>
               </li>
            {/each}
         </ol>
      {:else}
         <EmptyState icon={ScrollText} message='No activity yet. Calls from the other tabs appear here.' />
      {/if}
   </Panel>
</Page>

<style lang='scss'>
   .activity {
      &-list {
         display: flex;
         flex-direction: column;
         padding: 0;
         margin: 0;
         list-style: none;
      }

      // The message takes the rest of the line, and moves under the time and level when
      // that would leave it narrower than a readable column.
      &-item {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-1) var(--space-3);
         padding: var(--space-2) 0;

         & + & {
            border-top: 1px solid var(--color-border);
         }
      }

      &-time {
         color: var(--color-text-muted);
         font-variant-numeric: tabular-nums;
         font-size: var(--font-size-sm);
      }

      &-level {
         flex: 0 0 5.5rem;
      }

      &-message {
         flex: 1 1 16rem;
         min-width: 0;
         overflow-wrap: anywhere;
      }

      &-api {
         margin-inline-end: var(--space-1);
         color: var(--color-accent-text);
         font-size: var(--font-size-sm);
      }
   }
</style>
