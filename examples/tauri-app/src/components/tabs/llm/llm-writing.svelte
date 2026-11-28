<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import PencilLine from '@lucide/svelte/icons/pencil-line';
   import ScrollText from '@lucide/svelte/icons/scroll-text';

   import Button from '../../ui/button.svelte';
   import MarkdownOutput from '../../ui/markdown-output.svelte';
   import OperationOutput from '../../ui/operation-output.svelte';
   import Panel from '../../ui/panel.svelte';
   import ResultBlock from '../../ui/result-block.svelte';
   import SelectField from '../../ui/select-field.svelte';
   import TextField from '../../ui/text-field.svelte';
   import { rewriteTones } from '../../../lib/demo-config.js';
   import { formatDuration } from '../../../lib/format.js';
   import { Operation } from '../../../lib/Operation.svelte.js';

   /** @type {{ unavailable?: string }} */
   let { unavailable = '' } = $props();

   const summarize = new Operation('llm.summarize'),
         rewrite = new Operation('llm.rewrite');

   let summarizeInput = $state(
          'On-device models run inference locally, so prompts and documents never leave the machine. ' +
          'That removes network latency and works offline, but the models are smaller than hosted ones, ' +
          'with shorter context windows and less world knowledge. They suit summarizing, rewriting, ' +
          'classification and extraction better than open-ended research questions.',
       ),
       rewriteInput = $state('hey can u send me the report by tmrw? need it for the mtg thx'),
       tone = $state('professional');

   function runSummarize() {
      summarize.run(
         () => {
            return llm.summarize({ text: summarizeInput });
         },
         {
            summarize: (result) => {
               return `${result.summary.length} characters`;
            },
         },
      );
   }

   function runRewrite() {
      rewrite.run(
         () => {
            return llm.rewrite({ text: rewriteInput, tone });
         },
         {
            summarize: () => {
               return `${tone} tone`;
            },
         },
      );
   }
</script>

<div class='llmWriting'>
   <Panel title='Summarize' api='llm.summarize' {unavailable}>
      <TextField label='Text' bind:value={summarizeInput} multiline rows={6} disabled={summarize.isPending} />
      <div>
         <Button
            variant='primary'
            icon={ScrollText}
            label='Summarize'
            pendingLabel='Summarizing'
            isPending={summarize.isPending}
            disabled={!summarizeInput.trim() || Boolean(unavailable)}
            onclick={runSummarize}
         />
      </div>
      <OperationOutput operation={summarize} emptyMessage=''>
         {#snippet children(result)}
            <ResultBlock
               title='Summary'
               meta={[ summarize.durationMs !== null && formatDuration(summarize.durationMs) ]}
               copyText={result.summary}
               raw={result}
            >
               <MarkdownOutput text={result.summary} />
            </ResultBlock>
         {/snippet}
      </OperationOutput>
   </Panel>

   <Panel title='Rewrite' api='llm.rewrite' {unavailable}>
      <TextField label='Text' bind:value={rewriteInput} multiline rows={3} disabled={rewrite.isPending} />
      <SelectField label='Tone' bind:value={tone} options={rewriteTones} disabled={rewrite.isPending} />
      <div>
         <Button
            variant='primary'
            icon={PencilLine}
            label='Rewrite'
            pendingLabel='Rewriting'
            isPending={rewrite.isPending}
            disabled={!rewriteInput.trim() || Boolean(unavailable)}
            onclick={runRewrite}
         />
      </div>
      <OperationOutput operation={rewrite} emptyMessage=''>
         {#snippet children(result)}
            <ResultBlock
               title='Rewritten'
               meta={[ rewrite.durationMs !== null && formatDuration(rewrite.durationMs) ]}
               copyText={result.rewrittenText}
               raw={result}
            >
               <MarkdownOutput text={result.rewrittenText} />
            </ResultBlock>
         {/snippet}
      </OperationOutput>
   </Panel>
</div>

<style lang='scss'>
   .llmWriting {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(min(100%, var(--size-column-min)), 1fr));
      align-items: start;
      gap: var(--space-4);

   }
</style>
