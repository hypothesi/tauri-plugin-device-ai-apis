<script>
   import Wrench from '@lucide/svelte/icons/wrench';

   import MarkdownOutput from '../../ui/markdown-output.svelte';
   import ResultBlock from '../../ui/result-block.svelte';
   import { formatDuration } from '../../../lib/format.js';

   /**
    * Generated text with the tool calls the model made and its usage metadata. Used for
    * both complete and streaming responses.
    *
    * @type {{
    *    content: string,
    *    toolCalls?: import('@hypothesi/tauri-plugin-device-ai-apis').LlmToolCall[],
    *    finishReason?: string | null,
    *    usage?: import('@hypothesi/tauri-plugin-device-ai-apis').LlmUsage | null,
    *    durationMs?: number | null,
    *    isStreaming?: boolean,
    *    raw?: unknown,
    * }}
    */
   let {
      content,
      toolCalls = [],
      finishReason = null,
      usage = null,
      durationMs = null,
      isStreaming = false,
      raw,
   } = $props();

   /** @param {Record<string, unknown>} args */
   function formatArguments(args) {
      return Object.entries(args ?? {})
         .map(([ key, value ]) => {
            return `${key}: ${typeof value === 'string' ? value : JSON.stringify(value)}`;
         })
         .join(', ');
   }
</script>

<ResultBlock
   title={isStreaming ? 'Streaming response' : 'Response'}
   meta={[
      finishReason && `finish ${finishReason}`,
      usage?.totalTokens !== undefined && usage?.totalTokens !== null && `${usage.totalTokens} tokens`,
      durationMs !== null && formatDuration(durationMs),
   ]}
   copyText={isStreaming ? '' : content}
   raw={isStreaming ? undefined : raw}
   isBusy={isStreaming}
   data-testid='llm-response'
>
   {#if toolCalls.length}
      <ul class='llmResponse-tools' aria-label='Tool calls'>
         {#each toolCalls as call, index (call.id || index)}
            <li class='llmResponse-tool'>
               <Wrench size={12} aria-hidden='true' />
               <code>{call.name}({formatArguments(call.arguments)})</code>
            </li>
         {/each}
      </ul>
   {/if}
   <div aria-live='polite'>
      <MarkdownOutput text={content}>
         {#if isStreaming}<span class='llmResponse-cursor' aria-hidden='true'></span>{/if}
      </MarkdownOutput>
   </div>
</ResultBlock>

<style lang='scss'>
   .llmResponse {
      &-tools {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
         padding: 0;
         margin: 0;
         list-style: none;
      }

      &-tool {
         display: inline-flex;
         align-items: center;
         gap: var(--space-1);
         max-width: 100%;
         padding: 0.125rem var(--space-2);
         border-radius: var(--radius-sm);
         background: var(--color-accent-subtle);
         color: var(--color-accent-text);
         font-size: var(--font-size-xs);

         code {
            overflow: hidden;
            text-overflow: ellipsis;
            white-space: nowrap;
         }
      }

      &-cursor {
         display: inline-block;
         width: 0.5em;
         height: 1em;
         margin-inline-start: 0.125em;
         background: var(--color-accent);
         vertical-align: text-bottom;
         animation: blink 1s steps(2, start) infinite;
      }
   }

   @media (prefers-reduced-motion: reduce) {
      .llmResponse-cursor {
         animation: none;
      }
   }

   @keyframes blink {
      to {
         visibility: hidden;
      }
   }
</style>
