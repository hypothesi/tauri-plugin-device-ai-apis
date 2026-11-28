<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import Braces from '@lucide/svelte/icons/braces';
   import Play from '@lucide/svelte/icons/play';

   import Button from '../../ui/button.svelte';
   import OperationOutput from '../../ui/operation-output.svelte';
   import Panel from '../../ui/panel.svelte';
   import ResultBlock from '../../ui/result-block.svelte';
   import TextField from '../../ui/text-field.svelte';
   import { structuredExample } from '../../../lib/demo-config.js';
   import { formatDuration } from '../../../lib/format.js';
   import { Operation } from '../../../lib/Operation.svelte.js';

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

<Panel
   title='Structured output'
   api='llm.generateStructured'
   description='Constrain the answer to a JSON Schema. The plugin passes it as responseSchema and parses the reply.'
>
   <TextField label='Prompt' bind:value={prompt} multiline rows={3} disabled={structured.isPending} />
   <TextField
      label='Response schema'
      bind:value={schemaText}
      multiline
      rows={9}
      monospace
      hint={schemaError ? `Invalid JSON: ${schemaError}` : 'JSON Schema object.'}
      disabled={structured.isPending}
   />

   <div>
      <Button
         variant='primary'
         icon={Play}
         label='Generate JSON'
         pendingLabel='Generating'
         isPending={structured.isPending}
         disabled={!prompt.trim() || Boolean(schemaError)}
         onclick={run}
      />
   </div>

   <OperationOutput operation={structured} emptyIcon={Braces} emptyMessage='The parsed object appears here.'>
      {#snippet children(result)}
         <ResultBlock
            title='Parsed result'
            meta={[ structured.durationMs !== null && formatDuration(structured.durationMs) ]}
            copyText={JSON.stringify(result, null, 2)}
         >
            <pre class='llmStructured-json'>{JSON.stringify(result, null, 2)}</pre>
         </ResultBlock>
      {/snippet}
   </OperationOutput>
</Panel>

<style lang='scss'>
   .llmStructured-json {
      overflow: auto;
      font-size: var(--font-size-sm);
      line-height: var(--line-height-prose);
   }
</style>
