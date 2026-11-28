<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import Play from '@lucide/svelte/icons/play';

   import Button from '../../ui/button.svelte';
   import Disclosure from '../../ui/disclosure.svelte';
   import OperationOutput from '../../ui/operation-output.svelte';
   import Panel from '../../ui/panel.svelte';
   import ResultBlock from '../../ui/result-block.svelte';
   import TextField from '../../ui/text-field.svelte';
   import { structuredExample } from '../../../lib/demo-config.js';
   import { formatDuration } from '../../../lib/format.js';
   import { Operation } from '../../../lib/Operation.svelte.js';

   /** @type {{ unavailable?: string }} */
   let { unavailable = '' } = $props();

   const structured = new Operation('llm.generateStructured');

   let prompt = $state(structuredExample.prompt),
       schemaText = $state(structuredExample.schema);

   const schemaError = $derived.by(() => {
      try {
         JSON.parse(schemaText);
         return '';
      } catch (error) {
         return error instanceof Error ? error.message : String(error);
      }
   });

   const fieldCount = $derived.by(() => {
      try {
         return Object.keys(JSON.parse(schemaText).properties ?? {}).length;
      } catch {
         return 0;
      }
   });

   /** @param {unknown} value */
   function isRecord(value) {
      return typeof value === 'object' && value !== null && !Array.isArray(value);
   }

   /** @param {unknown} value */
   function formatValue(value) {
      return typeof value === 'string' ? value : JSON.stringify(value);
   }

   function run() {
      structured.run(
         () => {
            return llm.generateStructured(prompt, JSON.parse(schemaText));
         },
         {
            summarize: (result) => {
               return `${Object.keys(result ?? {}).length} field(s)`;
            },
         },
      );
   }
</script>

<Panel title='Structured output' api='llm.generateStructured' {unavailable}>
   <TextField label='Prompt' bind:value={prompt} multiline rows={3} disabled={structured.isPending || Boolean(unavailable)} />

   <Disclosure summary={schemaError ? 'Response schema: invalid JSON' : `Response schema: ${fieldCount} fields`}>
      <TextField
         label='JSON Schema'
         bind:value={schemaText}
         multiline
         rows={9}
         monospace
         hint={schemaError ? `Invalid JSON: ${schemaError}` : ''}
         disabled={structured.isPending}
      />
   </Disclosure>

   <div>
      <Button
         variant='primary'
         icon={Play}
         label='Generate JSON'
         pendingLabel='Generating'
         isPending={structured.isPending}
         disabled={!prompt.trim() || Boolean(schemaError) || Boolean(unavailable)}
         onclick={run}
      />
   </div>

   {#if !unavailable}
      <OperationOutput operation={structured} emptyMessage='The model fills the schema; the plugin parses its reply.'>
         {#snippet children(result)}
            <ResultBlock
               title='Parsed result'
               meta={[ structured.durationMs !== null && formatDuration(structured.durationMs) ]}
               copyText={JSON.stringify(result, null, 2)}
               raw={result}
               data-testid='structured-result'
            >
               {#if isRecord(result)}
                  <dl class='llmStructured-fields'>
                     {#each Object.entries(result) as [ key, value ] (key)}
                        <dt><code>{key}</code></dt>
                        <dd>{formatValue(value)}</dd>
                     {/each}
                  </dl>
               {:else}
                  <pre class='llmStructured-json'>{JSON.stringify(result, null, 2)}</pre>
               {/if}
            </ResultBlock>
         {/snippet}
      </OperationOutput>
   {/if}
</Panel>

<style lang='scss'>
   .llmStructured {
      &-fields {
         display: grid;
         grid-template-columns: max-content minmax(0, 1fr);
         align-items: baseline;
         gap: var(--space-2) var(--space-4);
         margin: 0;

         dt {
            color: var(--area-strong);
            font-size: var(--font-size-sm);
         }

         dd {
            margin: 0;
            font-size: var(--font-size-result);
            font-weight: var(--font-weight-medium);
            overflow-wrap: anywhere;
         }
      }

      &-json {
         overflow: auto;
         font-size: var(--font-size-sm);
         line-height: var(--line-height-prose);
      }
   }
</style>
