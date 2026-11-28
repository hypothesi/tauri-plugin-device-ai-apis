<script>
   import CircleCheck from '@lucide/svelte/icons/circle-check';
   import CircleDashed from '@lucide/svelte/icons/circle-dashed';
   import CircleMinus from '@lucide/svelte/icons/circle-minus';
   import CircleX from '@lucide/svelte/icons/circle-x';
   import LoaderCircle from '@lucide/svelte/icons/loader-circle';
   import Play from '@lucide/svelte/icons/play';
   import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
   import { onMount } from 'svelte';

   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import { log } from '../../lib/activity-log.svelte.js';
   import { device } from '../../lib/capabilities.svelte.js';
   import { describeError } from '../../lib/errors.js';
   import { formatDuration } from '../../lib/format.js';
   import { announce, beginTask } from '../../lib/status.svelte.js';
   import { listTests, runTests, summarizeResults } from '../../lib/test-suite.js';

   const STATUS_DISPLAY = Object.freeze({
      pending: { label: 'Queued', tone: 'neutral', icon: CircleDashed },
      running: { label: 'Running', tone: 'info', icon: LoaderCircle },
      pass: { label: 'Pass', tone: 'success', icon: CircleCheck },
      fail: { label: 'Fail', tone: 'danger', icon: CircleX },
      error: { label: 'Error', tone: 'danger', icon: TriangleAlert },
      skipped: { label: 'Skipped', tone: 'warning', icon: CircleMinus },
   });

   /** @type {import('../../lib/test-suite.js').TestCase[]} */
   let tests = [];

   let /** @type {import('../../lib/test-suite.js').TestResult[]} */
       results = $state([]),
       isRunning = $state(false),
       hasRun = $state(false),
       /** @type {import('../../lib/errors.js').DescribedError | null} */
       loadError = $state(null);

   const counts = $derived(summarizeResults(results)),
         failedCount = $derived(counts.fail + counts.error),
         summaryTone = $derived(failedCount > 0 ? 'danger' : 'success');

   async function run() {
      if (isRunning) {
         return;
      }

      const endTask = beginTask('Test suite');

      isRunning = true;
      log(`Running ${tests.length} tests`);

      try {
         results = await runTests({
            tests,
            capabilities: device.capabilities,
            onUpdate: (update) => {
               results = update;
            },
         });
         hasRun = true;

         const summary = summarizeResults(results),
               failures = summary.fail + summary.error,
               message =
                  `Tests finished: ${summary.pass} passed, ${summary.fail} failed, ` +
                  `${summary.error} errors, ${summary.skipped} skipped`;

         log(message, failures > 0 ? 'error' : 'success');
         announce(message);
      } finally {
         isRunning = false;
         endTask();
      }
   }

   onMount(async () => {
      try {
         tests = await listTests();
         results = tests.map((test) => {
            return { id: test.id, name: test.name, api: test.api, status: 'pending', details: '', durationMs: null };
         });
      } catch (error) {
         loadError = describeError(error);
      }
   });
</script>

<Page
   title='Tests'
   description='Calls each plugin API that needs no user input, using the bundled samples, and checks the answers. Features this device lacks are skipped, not failed.'
   layout='stack'
>
   <Panel title='Test suite' description={`${results.length} tests: API checks first, then one test per sample in public/samples/manifest.json.`}>
      {#snippet actions()}
         <Button
            variant='primary'
            icon={Play}
            label={hasRun ? 'Run again' : 'Run tests'}
            pendingLabel={`Running ${counts.pass + counts.fail + counts.error + counts.skipped + 1} of ${results.length}`}
            isPending={isRunning}
            disabled={results.length === 0}
            data-action='run-tests'
            onclick={run}
         />
      {/snippet}

      {#if loadError}
         <InlineError error={loadError} />
      {/if}

      <p class='tests-summary' role='status' data-testid='test-summary' data-state={isRunning ? 'running' : hasRun ? 'done' : 'idle'}>
         {#if hasRun && !isRunning}
            <StatusBadge
               tone={summaryTone}
               label={failedCount > 0 ? `${failedCount} of ${results.length} failed` : 'All runnable tests passed'}
            />
            <span class='tests-counts'>
               {counts.pass} passed, {counts.fail} failed, {counts.error} errors, {counts.skipped} skipped
            </span>
         {:else if isRunning}
            <span class='tests-counts'>Running...</span>
         {:else}
            <span class='tests-counts'>Not run yet.</span>
         {/if}
      </p>

      <ol class='tests-list'>
         {#each results as result (result.id)}
            {@const display = hasRun || isRunning ? STATUS_DISPLAY[result.status] : null}
            <li class='tests-item' data-test-id={result.id} data-status={result.status}>
               <div class='tests-itemStatus'>
                  {#if display}
                     <StatusBadge
                        tone={display.tone}
                        icon={display.icon}
                        label={display.label}
                        iconClass={result.status === 'running' ? 'icon icon--spin' : 'icon'}
                     />
                  {:else}
                     <StatusBadge label='Not run' />
                  {/if}
               </div>
               <div class='tests-itemBody'>
                  <p class='tests-itemName'>
                     {result.name}
                     <code>{result.api}()</code>
                  </p>
                  {#if result.details}
                     <p class='tests-itemDetails'>{result.details}</p>
                  {/if}
               </div>
               {#if result.durationMs !== null}
                  <span class='tests-itemDuration'>{formatDuration(result.durationMs)}</span>
               {/if}
            </li>
         {/each}
      </ol>
   </Panel>
</Page>

<style lang='scss'>
   .tests {
      &-summary {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2) var(--space-3);
      }

      &-counts {
         color: var(--color-text-muted);
      }

      &-list {
         display: flex;
         flex-direction: column;
         padding: 0;
         margin: 0;
         border: 1px solid var(--color-border);
         border-radius: var(--radius-md);
         list-style: none;
      }

      // The name and details move under the status when they would otherwise get a
      // column too narrow to read.
      &-item {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-2) var(--space-3);
         padding: var(--space-3);

         & + & {
            border-top: 1px solid var(--color-border);
         }
      }

      &-itemStatus {
         flex: 0 0 6.5rem;
      }

      &-itemBody {
         flex: 1 1 16rem;
         min-width: 0;
         display: flex;
         flex-direction: column;
         gap: var(--space-1);
      }

      &-itemName {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-1) var(--space-2);
         font-weight: var(--font-weight-medium);

         code {
            color: var(--color-accent-text);
            font-size: var(--font-size-sm);
            font-weight: var(--font-weight-regular);
         }
      }

      &-itemDetails {
         color: var(--color-text-muted);
         overflow-wrap: anywhere;
      }

      &-itemDuration {
         color: var(--color-text-muted);
         font-variant-numeric: tabular-nums;
         font-size: var(--font-size-sm);
      }
   }
</style>
