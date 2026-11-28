<script>
   import { llm } from '@hypothesi/tauri-plugin-device-ai-apis';
   import MessageSquare from '@lucide/svelte/icons/message-square';
   import Send from '@lucide/svelte/icons/send';
   import X from '@lucide/svelte/icons/x';
   import { onDestroy } from 'svelte';

   import Button from '../../ui/button.svelte';
   import EmptyState from '../../ui/empty-state.svelte';
   import InlineError from '../../ui/inline-error.svelte';
   import MarkdownOutput from '../../ui/markdown-output.svelte';
   import Panel from '../../ui/panel.svelte';
   import TextField from '../../ui/text-field.svelte';
   import { log } from '../../../lib/activity-log.svelte.js';
   import { Operation } from '../../../lib/Operation.svelte.js';

   /** @type {{ unavailable?: string }} */
   let { unavailable = '' } = $props();

   let nextMessageID = 0;

   const createSession = new Operation('llm.createSession'),
         send = new Operation('llm.sessionSend');

   let systemPrompt = $state('You are a friendly assistant. Keep answers under three sentences.'),
       message = $state(''),
       /** @type {string | null} */
       sessionID = $state(null),
       /** @type {{ id: number, role: 'user' | 'assistant', content: string }[]} */
       transcript = $state([]);

   async function start() {
      const id = await createSession.run(
         () => {
            return llm.createSession(systemPrompt.trim() ? { systemPrompt } : {});
         },
         {
            summarize: (result) => {
               return `session ${result.slice(0, 8)}`;
            },
         },
      );

      if (id) {
         sessionID = id;
         transcript = [];
         send.reset();
      }
   }

   async function sendMessage() {
      const text = message.trim(),
            id = sessionID;

      if (!text || !id || send.isPending) {
         return;
      }

      nextMessageID += 1;
      transcript = [ ...transcript, { id: nextMessageID, role: 'user', content: text } ];
      message = '';

      const result = await send.run(
         () => {
            return llm.sessionSend(id, text);
         },
         {
            summarize: (reply) => {
               return `${reply.content.length} characters`;
            },
         },
      );

      if (result) {
         nextMessageID += 1;
         transcript = [ ...transcript, { id: nextMessageID, role: 'assistant', content: result.content } ];
      }
   }

   async function end() {
      const id = sessionID;

      sessionID = null;
      transcript = [];
      send.reset();

      if (id) {
         try {
            await llm.destroySession(id);
            log(`llm.destroySession(): session ${id.slice(0, 8)} closed`);
         } catch (error) {
            log(`llm.destroySession(): ${String(error)}`, 'warning');
         }
      }
   }

   /** @param {KeyboardEvent} event */
   function handleKeydown(event) {
      if (event.key === 'Enter' && !event.shiftKey) {
         event.preventDefault();
         sendMessage();
      }
   }

   onDestroy(() => {
      if (sessionID) {
         llm.destroySession(sessionID).catch(() => {});
      }
   });
</script>

<Panel title='Chat session' api={sessionID ? 'llm.sessionSend' : 'llm.createSession'} {unavailable}>
   {#snippet actions()}
      {#if sessionID}
         <Button size='sm' variant='danger' icon={X} label='End session' onclick={end} />
      {/if}
   {/snippet}

   {#if sessionID}
      <ol class='llmChat-transcript' role='log' aria-label='Conversation'>
         {#each transcript as entry (entry.id)}
            <li class={['llmChat-message', `llmChat-message--${entry.role}`]}>
               <span class='llmChat-role'>{entry.role === 'user' ? 'You' : 'Model'}</span>
               {#if entry.role === 'assistant'}
                  <MarkdownOutput text={entry.content} />
               {:else}
                  <p class='llmChat-content'>{entry.content}</p>
               {/if}
            </li>
         {:else}
            <li class='llmChat-placeholder'>Session <code>{sessionID.slice(0, 8)}</code> is open.</li>
         {/each}
         {#if send.isPending}
            <li class='llmChat-message llmChat-message--assistant llmChat-message--pending'>
               <span class='llmChat-role'>Model</span>
               <p class='llmChat-content'>Thinking...</p>
            </li>
         {/if}
      </ol>

      {#if send.error}
         <InlineError error={send.error} />
      {/if}

      <div class='llmChat-composer'>
         <div class='llmChat-input'>
            <TextField label='Message' bind:value={message} placeholder='Ask a follow-up question' onkeydown={handleKeydown} />
         </div>
         <Button
            variant='primary'
            icon={Send}
            label='Send'
            pendingLabel='Sending'
            isPending={send.isPending}
            disabled={!message.trim()}
            onclick={sendMessage}
         />
      </div>
   {:else}
      <TextField label='System prompt' bind:value={systemPrompt} multiline rows={2} disabled={createSession.isPending || Boolean(unavailable)} />
      <div>
         <Button
            variant='primary'
            icon={MessageSquare}
            label='Start session'
            pendingLabel='Starting'
            isPending={createSession.isPending}
            disabled={Boolean(unavailable)}
            onclick={start}
         />
      </div>
      {#if createSession.error}
         <InlineError error={createSession.error} />
      {:else if !unavailable}
         <EmptyState message='The session keeps the conversation on the device between messages.' />
      {/if}
   {/if}
</Panel>

<style lang='scss'>
   .llmChat {
      &-transcript {
         display: flex;
         flex-direction: column;
         gap: var(--space-2);
         overflow-y: auto;
         max-height: 26rem;
         padding: var(--space-3);
         margin: 0;
         border: 1px solid var(--color-border);
         border-radius: var(--radius-md);
         background: var(--color-inset);
         list-style: none;
      }

      &-placeholder {
         color: var(--color-text-muted);
      }

      &-message {
         display: flex;
         flex-direction: column;
         gap: var(--space-1);
         max-width: min(42rem, 90%);
         padding: var(--space-2) var(--space-3);
         border-radius: var(--radius-lg);

         @include enter;

         &--user {
            align-self: flex-end;
            background: var(--area-solid);
            color: var(--area-on);
         }

         &--assistant {
            align-self: flex-start;
            border: 1px solid var(--color-border);
            background: var(--color-surface);
         }

         &--pending {
            color: var(--color-text-muted);
         }
      }

      &-role {
         font-size: var(--font-size-xs);
         font-weight: var(--font-weight-semibold);
         opacity: 0.8;
      }

      &-content {
         line-height: var(--line-height-prose);
         white-space: pre-wrap;
      }

      &-composer {
         display: flex;
         align-items: flex-end;
         gap: var(--space-2);
      }

      &-input {
         flex: 1;
         min-width: 0;
      }
   }
</style>
