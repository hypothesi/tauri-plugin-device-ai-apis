<script>
   import { vision } from '@hypothesi/tauri-plugin-device-ai-apis';
   import ImageIcon from '@lucide/svelte/icons/image';
   import Play from '@lucide/svelte/icons/play';
   import ScanEye from '@lucide/svelte/icons/scan-eye';

   import Button from '../ui/button.svelte';
   import CheckboxField from '../ui/checkbox-field.svelte';
   import EmptyState from '../ui/empty-state.svelte';
   import FilePicker from '../ui/file-picker.svelte';
   import InlineError from '../ui/inline-error.svelte';
   import Meter from '../ui/meter.svelte';
   import OperationOutput from '../ui/operation-output.svelte';
   import Page from '../ui/page.svelte';
   import Panel from '../ui/panel.svelte';
   import RangeField from '../ui/range-field.svelte';
   import ResultBlock from '../ui/result-block.svelte';
   import SegmentedTabs from '../ui/segmented-tabs.svelte';
   import SelectField from '../ui/select-field.svelte';
   import StatusBadge from '../ui/status-badge.svelte';
   import { listFeatureKeys, sampleImages } from '../../lib/demo-config.js';
   import { describeError } from '../../lib/errors.js';
   import { blobToDataURL, dataURLToBase64, fetchSample } from '../../lib/files.js';
   import { formatDuration, formatPercent } from '../../lib/format.js';
   import { Operation } from '../../lib/Operation.svelte.js';

   const tools = Object.freeze([
      { id: 'text', label: 'Text' },
      { id: 'barcodes', label: 'Barcodes' },
      { id: 'faces', label: 'Faces' },
      { id: 'classify', label: 'Classify' },
   ]);

   const recognitionLevels = Object.freeze([
      { value: 'accurate', label: 'Accurate' },
      { value: 'fast', label: 'Fast' },
   ]);

   /** @type {Record<string, Operation<any>>} */
   const operations = {
      text: new Operation('vision.recognizeText'),
      barcodes: new Operation('vision.detectBarcodes'),
      faces: new Operation('vision.detectFaces'),
      classify: new Operation('vision.classifyImage'),
   };

   let tool = $state('text'),
       /** @type {{ dataURL: string, name: string } | null} */
       image = $state(null),
       /** @type {import('../../lib/errors.js').DescribedError | null} */
       imageError = $state(null),
       isLoadingImage = $state(false),
       recognitionLevel = $state('accurate'),
       detectLandmarks = $state(true),
       classifyAttributes = $state(true),
       maxResults = $state(5),
       minConfidence = $state(0.1);

   const operation = $derived(operations[tool]),
         isBusy = $derived(isLoadingImage || Object.values(operations).some((op) => {
            return op.isPending;
         })),
         overlayBoxes = $derived(listOverlayBoxes(tool, operation.result));

   /**
    * @param {string} activeTool
    * @param {any} result
    * @returns {{ key: string, box: import('@hypothesi/tauri-plugin-device-ai-apis').BoundingBox, label: string }[]}
    */
   function listOverlayBoxes(activeTool, result) {
      if (!result) {
         return [];
      }

      if (activeTool === 'text') {
         return result.blocks.map((block, index) => {
            return { key: `t${index}`, box: block.boundingBox, label: block.text };
         });
      }

      if (activeTool === 'barcodes' || activeTool === 'faces') {
         return result.map((item, index) => {
            return { key: `${activeTool}${index}`, box: item.boundingBox, label: item.rawValue ?? `Face ${index + 1}` };
         });
      }

      return [];
   }

   /**
    * @param {Blob} blob
    * @param {string} name
    */
   async function useImage(blob, name) {
      isLoadingImage = true;
      imageError = null;

      try {
         image = { dataURL: await blobToDataURL(blob), name };
         // Results describe the previous image, so they would be wrong next to the new one.
         Object.values(operations).forEach((op) => {
            op.reset();
         });
      } catch (error) {
         imageError = describeError(error);
      } finally {
         isLoadingImage = false;
      }
   }

   /** @param {File} file */
   function useFile(file) {
      useImage(file, file.name);
   }

   /** @param {typeof sampleImages[number]} sample */
   async function useSample(sample) {
      isLoadingImage = true;

      try {
         await useImage(await fetchSample(sample.file), sample.file);
         tool = sample.tool;
      } catch (error) {
         imageError = describeError(error);
         isLoadingImage = false;
      }
   }

   function analyze() {
      if (!image) {
         return;
      }

      const source = { base64: dataURLToBase64(image.dataURL) };

      if (tool === 'text') {
         operations.text.run(
            () => {
               return vision.recognizeText(source, { recognitionLevel });
            },
            {
               summarize: (result) => {
                  return `${result.blocks.length} text block(s)`;
               },
            },
         );
         return;
      }

      if (tool === 'barcodes') {
         operations.barcodes.run(
            () => {
               return vision.detectBarcodes(source);
            },
            {
               summarize: (result) => {
                  return `${result.length} barcode(s)`;
               },
            },
         );
         return;
      }

      if (tool === 'faces') {
         operations.faces.run(
            () => {
               return vision.detectFaces(source, { detectLandmarks, classifyAttributes });
            },
            {
               summarize: (result) => {
                  return `${result.length} face(s)`;
               },
            },
         );
         return;
      }

      operations.classify.run(
         () => {
            return vision.classifyImage(source, { maxResults, minConfidence });
         },
         {
            summarize: (result) => {
               return `${result.length} label(s)`;
            },
         },
      );
   }

   /** @param {import('@hypothesi/tauri-plugin-device-ai-apis').BoundingBox} box */
   function formatBox(box) {
      return `x ${formatPercent(box.x)} y ${formatPercent(box.y)}, ${formatPercent(box.width)} x ${formatPercent(box.height)}`;
   }

   /** @param {number | undefined} angle */
   function formatAngle(angle) {
      return angle === undefined ? null : `${angle.toFixed(1)} deg`;
   }
</script>

<Page
   title='Vision'
   description='Run text recognition, barcode decoding, face detection and image classification on a still image.'
   featureKeys={listFeatureKeys('vision')}
>
   <Panel title='Image' description='Use a bundled sample or choose your own file. The image never leaves the device.'>
      <div class='vision-sources'>
         <FilePicker label='Choose image' disabled={isBusy} data-action='choose-image' onSelect={useFile} />
         <span class='vision-sourcesLabel' id='vision-samples-label'>or a sample:</span>
         <div class='vision-samples' role='group' aria-labelledby='vision-samples-label'>
            {#each sampleImages as sample (sample.file)}
               <Button
                  size='sm'
                  label={sample.label}
                  disabled={isBusy}
                  aria-pressed={image?.name === sample.file}
                  data-sample={sample.file}
                  onclick={() => {
                     useSample(sample);
                  }}
               />
            {/each}
         </div>
      </div>

      {#if imageError}
         <InlineError error={imageError} />
      {/if}

      {#if image}
         <figure class='vision-preview'>
            <div class='vision-stage'>
               <img src={image.dataURL} alt={`Selected image ${image.name}`} />
               <!-- Boxes use physical left/top: they are image coordinates, not text flow. -->
               {#each overlayBoxes as overlay (overlay.key)}
                  <span
                     class='vision-box'
                     style:left={formatPercent(overlay.box.x, 2)}
                     style:top={formatPercent(overlay.box.y, 2)}
                     style:width={formatPercent(overlay.box.width, 2)}
                     style:height={formatPercent(overlay.box.height, 2)}
                     title={overlay.label}
                     aria-hidden='true'
                  ></span>
               {/each}
            </div>
            <figcaption class='vision-caption'>
               <code>{image.name}</code>
               {#if overlayBoxes.length}
                  <span>{overlayBoxes.length} region(s) outlined</span>
               {/if}
            </figcaption>
         </figure>
      {:else}
         <EmptyState icon={ImageIcon} message='No image selected yet.' />
      {/if}
   </Panel>

   <Panel
      title='Analysis'
      api={operation.api}
      description='Pick what to look for, adjust its options, then run it on the image.'
   >
      <SegmentedTabs items={tools} bind:value={tool} idPrefix='vision' label='Vision API' />

      <div
         class='vision-toolPanel'
         id={`vision-panel-${tool}`}
         role='tabpanel'
         aria-labelledby={`vision-tab-${tool}`}
      >
         {#if tool === 'text'}
            <SelectField
               label='Recognition level'
               bind:value={recognitionLevel}
               options={recognitionLevels}
               hint='Fast trades accuracy for speed (OcrOptions.recognitionLevel).'
               disabled={isBusy}
            />
         {:else if tool === 'faces'}
            <CheckboxField label='Detect landmarks' bind:checked={detectLandmarks} disabled={isBusy} />
            <CheckboxField label='Classify attributes' hint='Smiling and eyes-open probabilities.' bind:checked={classifyAttributes} disabled={isBusy} />
         {:else if tool === 'classify'}
            <RangeField label='Maximum labels' bind:value={maxResults} min={1} max={20} disabled={isBusy} />
            <RangeField
               label='Minimum confidence'
               bind:value={minConfidence}
               min={0}
               max={0.9}
               step={0.05}
               format={formatPercent}
               disabled={isBusy}
            />
         {:else}
            <p class='vision-note'>Detects every supported 1D and 2D format.</p>
         {/if}

         <div>
            <Button
               variant='primary'
               icon={Play}
               label={`Run ${operation.api}()`}
               pendingLabel='Running'
               isPending={operation.isPending}
               disabled={!image || (isBusy && !operation.isPending)}
               data-action='analyze'
               onclick={analyze}
            />
         </div>

         <OperationOutput {operation} emptyIcon={ScanEye} emptyMessage={image ? 'Run the analysis to see results.' : 'Choose an image first.'}>
            {#snippet children(result)}
               {@const meta = operation.durationMs === null ? [] : [ formatDuration(operation.durationMs) ]}
               {#if tool === 'text'}
                  <ResultBlock
                     title='Recognized text'
                     meta={[ `${result.blocks.length} block(s)`, ...meta ]}
                     copyText={result.text}
                     raw={result}
                     data-testid='vision-result'
                  >
                     <pre class='vision-text'>{result.text || '(No text found)'}</pre>
                  </ResultBlock>
               {:else if tool === 'barcodes'}
                  <ResultBlock title='Barcodes' meta={[ `${result.length} found`, ...meta ]} raw={result} data-testid='vision-result'>
                     {#each result as barcode, index (index)}
                        <div class='vision-item'>
                           <div class='vision-itemHeader'>
                              <StatusBadge tone='info' label={barcode.format} />
                              <code class='vision-value'>{barcode.rawValue}</code>
                           </div>
                           {#if barcode.parsedData !== undefined && barcode.parsedData !== null}
                              <p class='vision-subheading'>Parsed data</p>
                              <pre class='vision-parsed'>{JSON.stringify(barcode.parsedData, null, 2)}</pre>
                           {/if}
                        </div>
                     {:else}
                        <p class='vision-note'>No barcodes found in this image.</p>
                     {/each}
                  </ResultBlock>
               {:else if tool === 'faces'}
                  <ResultBlock title='Faces' meta={[ `${result.length} found`, ...meta ]} raw={result} data-testid='vision-result'>
                     {#each result as face, index (index)}
                        <div class='vision-item'>
                           <div class='vision-itemHeader'>
                              <strong>Face {index + 1}</strong>
                              <span class='vision-muted'>{formatBox(face.boundingBox)}</span>
                           </div>
                           {#if face.rollAngle !== undefined || face.yawAngle !== undefined}
                              <p class='vision-muted'>
                                 {[ formatAngle(face.rollAngle) && `roll ${formatAngle(face.rollAngle)}`, formatAngle(face.yawAngle) && `yaw ${formatAngle(face.yawAngle)}` ]
                                    .filter(Boolean)
                                    .join(', ')}
                              </p>
                           {/if}
                           {#if face.attributes}
                              {#if face.attributes.smilingProbability !== undefined}
                                 <Meter label='Smiling' value={face.attributes.smilingProbability} />
                              {/if}
                              {#if face.attributes.leftEyeOpenProbability !== undefined}
                                 <Meter label='Left eye open' value={face.attributes.leftEyeOpenProbability} />
                              {/if}
                              {#if face.attributes.rightEyeOpenProbability !== undefined}
                                 <Meter label='Right eye open' value={face.attributes.rightEyeOpenProbability} />
                              {/if}
                           {/if}
                           {#if face.landmarks}
                              <p class='vision-muted'>Landmarks: {Object.keys(face.landmarks).join(', ') || 'none'}</p>
                           {/if}
                        </div>
                     {:else}
                        <p class='vision-note'>No faces found in this image.</p>
                     {/each}
                  </ResultBlock>
               {:else}
                  <ResultBlock title='Labels' meta={[ `${result.length} label(s)`, ...meta ]} raw={result} data-testid='vision-result'>
                     {#each result as label (label.identifier)}
                        <Meter label={label.identifier} value={label.confidence} />
                     {:else}
                        <p class='vision-note'>No labels above the minimum confidence.</p>
                     {/each}
                  </ResultBlock>
               {/if}
            {/snippet}
         </OperationOutput>
      </div>
   </Panel>
</Page>

<style lang='scss'>
   .vision {
      &-sources {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2);
      }

      &-sourcesLabel {
         color: var(--color-text-muted);
      }

      &-samples {
         display: flex;
         flex-wrap: wrap;
         gap: var(--space-1);
      }

      &-preview {
         display: flex;
         flex-direction: column;
         gap: var(--space-2);
      }

      &-stage {
         position: relative;
         align-self: center;
         overflow: hidden;
         border: 1px solid var(--color-border);
         border-radius: var(--radius-md);
         background: var(--color-surface-sunken);

         img {
            max-height: 22rem;
            object-fit: contain;
         }
      }

      &-box {
         position: absolute;
         border: 2px solid var(--color-overlay-stroke);
         border-radius: var(--radius-sm);
         box-shadow: 0 0 0 1px rgb(0 0 0 / 50%);
         pointer-events: none;
      }

      &-caption {
         display: flex;
         flex-wrap: wrap;
         justify-content: space-between;
         gap: var(--space-2);
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
      }

      &-toolPanel {
         display: flex;
         flex-direction: column;
         gap: var(--space-4);
      }

      &-note,
      &-muted {
         color: var(--color-text-muted);
      }

      &-muted {
         font-size: var(--font-size-sm);
      }

      &-text {
         overflow: auto;
         max-height: 20rem;
         font-size: var(--font-size-sm);
         line-height: var(--line-height-prose);
         white-space: pre-wrap;
      }

      &-item {
         display: flex;
         flex-direction: column;
         gap: var(--space-2);

         & + & {
            padding-top: var(--space-3);
            border-top: 1px solid var(--color-border);
         }
      }

      &-itemHeader {
         display: flex;
         flex-wrap: wrap;
         align-items: center;
         gap: var(--space-2);
      }

      &-value {
         overflow-wrap: anywhere;
      }

      &-subheading {
         color: var(--color-text-muted);
         font-size: var(--font-size-sm);
         font-weight: var(--font-weight-medium);
      }

      &-parsed {
         overflow: auto;
         font-size: var(--font-size-sm);
      }
   }
</style>
