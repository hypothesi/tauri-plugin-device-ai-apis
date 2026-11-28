<script>
   import CircleCheck from '@lucide/svelte/icons/circle-check';
   import CircleDashed from '@lucide/svelte/icons/circle-dashed';
   import CircleMinus from '@lucide/svelte/icons/circle-minus';
   import CircleX from '@lucide/svelte/icons/circle-x';
   import LoaderCircle from '@lucide/svelte/icons/loader-circle';
   import FlaskConical from '@lucide/svelte/icons/flask-conical';
   import Play from '@lucide/svelte/icons/play';
   import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
   import { onMount } from 'svelte';

   import Button from '../ui/button.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Page from '../ui/page.svelte';
   import SegmentMeter from '../ui/segment-meter.svelte';
   import { log } from '../../lib/activity-log.svelte.js';
   import { device } from '../../lib/capabilities.svelte.js';
   import { describeError } from '../../lib/errors.js';
   import { formatDuration } from '../../lib/format.js';
   import { announce, beginTask } from '../../lib/status.svelte.js';
   import { listTests, runTests, summarizeResults } from '../../lib/test-suite.js';

   const STATUS_DISPLAY = Object.freeze({
      pending: { label: 'Queued', tone: 'neutral', icon: CircleDashed },
      running: { label: 'Running', tone: 'area', icon: LoaderCircle },
      pass: { label: 'Pass', tone: 'success', icon: CircleCheck },
      fail: { label: 'Fail', tone: 'danger', icon: CircleX },
      error: { label: 'Error', tone: 'danger', icon: TriangleAlert },
      skipped: { label: 'Skipped', tone: 'warning', icon: CircleMinus },
   });

   const SEGMENT_TONES = Object.freeze({
      pending: 'off',
      running: 'pending',
      pass: 'success',
      fail: 'danger',
      error: 'danger',
      skipped: 'warning',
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
         segments = $derived(
            results.map((result) => {
               return { key: result.id, tone: SEGMENT_TONES[result.status] };
            }),
         );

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
   description='Every API that needs no input, run against the bundled samples.'
   icon={FlaskConical}
   layout='stack'
>
   {#snippet figure()}
      <div class='tests-figure' role='status' data-testid='test-summary' data-state={isRunning ? 'running' : hasRun ? 'done' : 'idle'}>
         <span class='tests-figureValue'>
            {#if hasRun || isRunning}
               {counts.pass}
               <span class='tests-figureTotal'>of {results.length} passed</span>
            {:else}
               <span class='tests-figureTotal'>{results.length} tests</span>
            {/if}
         </span>
         {#if results.length}
            <SegmentMeter {segments} label={`${counts.pass} passed, ${failedCount} failed, ${counts.skipped} skipped`} />
         {/if}
      </div>
   {/snippet}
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

   {#if hasRun && !isRunning && (failedCount > 0 || counts.skipped > 0)}
      <p class='tests-note'>
         {failedCount} failed, {counts.skipped} skipped. Skipped tests cover features this device does not have.
      </p>
   {/if}

   <ol class='tests-list'>
      {#each results as result (result.id)}
         {@const display = hasRun || isRunning ? STATUS_DISPLAY[result.status] : null}
         <li class='tests-item' data-test-id={result.id} data-status={result.status}>
            <div class={['tests-itemStatus', display && `tests-itemStatus--${display.tone}`]}>
               {#if display}
                  <display.icon class={result.status === 'running' ? 'icon icon--spin' : 'icon'} aria-hidden='true' />
                  {display.label}
               {:else}
                  <CircleDashed class='icon' aria-hidden='true' />
                  <span class='sr-only'>Not run</span>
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
</Page>

<style lang='scss'>
   .tests {
      &-figure {
         display: flex;
         flex-direction: column;
         align-items: flex-end;
         gap: var(--space-2);
      }

      &-figureValue {
         display: flex;
         align-items: baseline;
         gap: var(--space-2);
         font-size: var(--font-size-3xl);
         font-weight: var(--font-weight-bold);
         font-variant-numeric: tabular-nums;
         letter-spacing: var(--tracking-tight);
         line-height: 1;
      }

      &-figureTotal {
         color: var(--color-text-faint);
         font-size: var(--font-size-lg);
         font-weight: var(--font-weight-medium);
         letter-spacing: 0;
      }

      &-note {
         color: var(--color-text-muted);

         @include enter;
      }

      &-list {
         display: flex;
         flex-direction: column;
         padding: 0;
         margin: 0;
         border: 1px solid var(--color-border);
         border-radius: var(--radius-lg);
         background: var(--color-surface);
         box-shadow: var(--shadow-1);
         list-style: none;

         @include enter;
      }

      // The name and details move under the status when they would otherwise get a
      // column too narrow to read.
      &-item {
         display: flex;
         flex-wrap: wrap;
         align-items: baseline;
         gap: var(--space-2) var(--space-3);
         padding: var(--space-3) var(--space-4);
         transition: background-color var(--duration-normal) var(--easing-standard);

         & + & {
            border-top: 1px solid var(--color-border);
         }

         &[data-status='running'] {
            background: var(--area-subtle);
         }

         &:first-child {
            border-start-start-radius: inherit;
            border-start-end-radius: inherit;
         }

         &:last-child {
            border-end-start-radius: inherit;
            border-end-end-radius: inherit;
         }
      }

      &-itemStatus {
         display: flex;
         flex: 0 0 5.5rem;
         align-items: center;
         gap: var(--space-2);
         align-self: center;
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
         font-weight: var(--font-weight-medium);

         &--area {
            color: var(--area-strong);
         }

         &--success {
            color: var(--color-success);
         }

         &--warning {
            color: var(--color-warning);
         }

         &--danger {
            color: var(--color-danger);
         }

         // A finished test's icon is a new element, so this runs as each result arrives.
         &--success,
         &--warning,
         &--danger {
            :global(.icon) {
               @include pop;
            }
         }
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
            color: var(--color-text-faint);
            font-size: var(--font-size-xs);
            font-weight: var(--font-weight-regular);
         }
      }

      &-itemDetails {
         color: var(--color-text-faint);
         font-size: var(--font-size-sm);
         overflow-wrap: anywhere;
      }

      &-itemDuration {
         color: var(--color-text-faint);
         font-variant-numeric: tabular-nums;
         font-size: var(--font-size-sm);
      }
   }
</style>
